/** Writes the Apple app's client: `node generate-swift.ts <openapi.json> <API.swift>`. */
import { readFileSync, writeFileSync } from 'node:fs'

interface Schema {
  $ref?: string
  type?: string | string[]
  description?: string
  enum?: string[]
  items?: Schema
  required?: string[]
  properties?: Record<string, Schema>
  additionalProperties?: Schema
  allOf?: Schema[]
  oneOf?: Schema[]
}
type Content = Record<string, { schema?: Schema }>
interface Operation {
  operationId: string
  description?: string
  parameters?: { name: string; in: 'path' | 'query'; required?: boolean; schema: Schema }[]
  requestBody?: { content: Content }
  responses: Record<string, { content?: Content }>
}
interface Description {
  paths: Record<string, Record<string, Operation>>
  components: { schemas: Record<string, Schema> }
}

const [from, to] = process.argv.slice(2)
if (!from || !to) throw new Error('usage: node generate-swift.ts <openapi.json> <API.swift>')
const { paths, components } = JSON.parse(readFileSync(from, 'utf8')) as Description

const camel = (name: string) => name.replace(/[-_](\w)/g, (_, letter: string) => letter.toUpperCase())
const nameOf = (ref: string) => ref.split('/').pop()!
const isNull = (s: Schema) => s.type === 'null'

function typeOf(s: Schema): string {
  if (s.$ref) return nameOf(s.$ref)
  if (s.oneOf) return typeOf(s.oneOf.find((one) => !isNull(one))!) + (s.oneOf.some(isNull) ? '?' : '')
  if (Array.isArray(s.type)) return `${typeOf({ ...s, type: s.type.find((t) => t !== 'null')! })}?`
  switch (s.type) {
    case 'string':
      return 'String'
    case 'boolean':
      return 'Bool'
    case 'number':
      return 'Double'
    case 'integer':
      return 'Int'
    case 'array':
      return `[${typeOf(s.items!)}]`
    case 'object':
      if (s.additionalProperties) return `[String: ${typeOf(s.additionalProperties)}]`
  }
  throw new Error(`no Swift type for ${JSON.stringify(s)}`)
}

function comment(text: string | undefined, indent = '') {
  const lines = text ? text.split('\n') : []
  return lines.map((line) => `${indent}/// ${line.trim()}\n`).join('')
}

interface Field {
  name: string
  type: string
  /** What it means to leave it out, if not that it is not known. */
  otherwise?: string
  about?: string
}

function fields(s: Schema): Field[] {
  if (s.$ref) return fields(components.schemas[nameOf(s.$ref)]!)
  if (s.allOf) return s.allOf.flatMap(fields)
  return Object.entries(s.properties ?? {}).map(([name, p]) => {
    const type = typeOf(p)
    const field = { name, type, about: p.description }
    if (s.required?.includes(name) || type.endsWith('?')) return field
    if (type === 'Bool') return { ...field, otherwise: 'false' }
    if (type.startsWith('[')) return { ...field, otherwise: '[]' }
    return { ...field, type: `${type}?` }
  })
}

function record(name: string, all: Field[]) {
  const has = (f: Field) =>
    `${comment(f.about, '    ')}    var ${camel(f.name)}: ${f.type}${f.otherwise ? ` = ${f.otherwise}` : ''}\n`
  let text = `nonisolated struct ${name}: ${sent.has(name) ? 'Codable' : 'Decodable'}, Hashable, Sendable {\n${all.map(has).join('')}`
  if (all.some((f) => f.otherwise || camel(f.name) !== f.name)) {
    const key = (f: Field) => `        case ${camel(f.name)}${camel(f.name) === f.name ? '' : ` = "${f.name}"`}\n`
    text += `\n    enum CodingKeys: String, CodingKey {\n${all.map(key).join('')}    }\n`
  }
  text += '}\n'
  // Swift refuses an answer that leaves something out, whatever it means.
  if (all.some((f) => f.otherwise)) {
    const read = (f: Field) => {
      const absent = f.otherwise ?? f.type.endsWith('?')
      const type = f.type.replace('?', '')
      const rest = f.otherwise ? ` ?? ${f.otherwise}` : ''
      return `        ${camel(f.name)} = try all.decode${absent ? 'IfPresent' : ''}(${type}.self, forKey: .${camel(f.name)})${rest}\n`
    }
    text += `
nonisolated extension ${name} {
    init(from decoder: any Decoder) throws {
        let all = try decoder.container(keyedBy: CodingKeys.self)
${all.map(read).join('')}    }
}
`
  }
  return text
}

/** One of several, told apart by a field that has another word in each. */
function choice(name: string, s: Schema) {
  const wordOf = (one: Schema, tag: string) =>
    [one, ...(one.allOf ?? [])].flatMap((part) => part.properties?.[tag]?.enum ?? [])[0]!
  const tag = Object.entries(s.oneOf![0]!.properties ?? s.oneOf![0]!.allOf!.at(-1)!.properties!).find(
    ([, p]) => p.enum?.length === 1,
  )![0]
  const all = s.oneOf!.map((one) => {
    const word = wordOf(one, tag)
    return { word, about: one.description, rest: fields(one).filter((f) => f.name !== tag) }
  })
  const cases = all.map(({ word, about, rest }) => {
    const takes = rest.map((f) => `${camel(f.name)}: ${f.type}`).join(', ')
    return `${comment(about, '    ')}    case ${camel(word)}${takes && `(${takes})`}\n`
  })
  const keys = [...new Set([tag, ...all.flatMap(({ rest }) => rest.map((f) => f.name))])]
  const reads = all.map(({ word, rest }) => {
    const takes = rest.map((f) => `${camel(f.name)}: all.decode(${f.type}.self, forKey: .${camel(f.name)})`)
    const value = `.${camel(word)}${takes.length > 0 ? `(${takes.join(', ')})` : ''}`
    return `        case "${word}": self = ${takes.length > 0 ? 'try ' : ''}${value}\n`
  })
  return `nonisolated enum ${name}: Decodable, Hashable, Sendable {
${cases.join('')}
    enum CodingKeys: String, CodingKey {
        case ${keys.map((key) => (camel(key) === key ? key : `${camel(key)} = "${key}"`)).join(', ')}
    }

    init(from decoder: any Decoder) throws {
        let all = try decoder.container(keyedBy: CodingKeys.self)
        switch try all.decode(String.self, forKey: .${camel(tag)}) {
${reads.join('')}        case let word:
            throw DecodingError.dataCorruptedError(forKey: .${camel(tag)}, in: all, debugDescription: word)
        }
    }
}
`
}

function declaration([name, s]: [string, Schema]) {
  const about = comment(s.description)
  if (s.oneOf) return about + choice(name, s)
  if (!s.enum) return about + record(name, fields(s))
  const words = s.enum.map((w) => `    case ${camel(w)}${camel(w) === w ? '' : ` = "${w}"`}\n`)
  return `${about}nonisolated enum ${name}: String, Codable, CaseIterable, Sendable {\n${words.join('')}}\n`
}

/** What the app sends or writes on the device, and what that is made of. The rest is only read. */
const sent = new Set<string>()
function sends(s: Schema | undefined) {
  if (!s) return
  if (s.$ref && !sent.has(nameOf(s.$ref))) {
    sent.add(nameOf(s.$ref))
    sends(components.schemas[nameOf(s.$ref)])
  }
  const parts = [s.items, s.additionalProperties, ...Object.values(s.properties ?? {})]
  for (const part of [...parts, ...(s.allOf ?? []), ...(s.oneOf ?? [])]) sends(part)
}

const answerOf = (content: Content | undefined) => content?.['application/json']?.schema

function operation(path: string, method: string, o: Operation) {
  const good = Object.entries(o.responses).find(([status]) => status.startsWith('2'))!
  const answer = answerOf(good[1].content)
  const body = answerOf(o.requestBody?.content)
  const all = o.parameters ?? []
  const takes = [
    ...[...all]
      .sort((a, b) => Number(!!b.required) - Number(!!a.required))
      .map((p) => `${camel(p.name)}: ${typeOf(p.schema).replace('?', '')}${p.required ? '' : '? = nil'}`),
    ...(body ? [`_ body: ${typeOf(body)}`] : []),
  ]
  const word = (p: { name: string; required?: boolean; schema: Schema }) =>
    p.schema.$ref ? `${camel(p.name)}${p.required ? '' : '?'}.rawValue` : camel(p.name)
  const query = all.filter((p) => p.in === 'query').map((p) => `("${p.name}", ${word(p)})`)
  const address = path.replace(/\{(\w+)\}/g, (_, name: string) => `\\(segment(${camel(name)}))`)
  const gives = [
    `"${method.toUpperCase()}"`,
    `"${address}"`,
    ...(query.length > 0 ? [`query: [${query.join(', ')}]`] : []),
    ...(body ? ['body: body'] : []),
  ]
  return `nonisolated extension Call where Answer == ${answer ? typeOf(answer) : 'Nothing'} {
${comment(o.description, '    ')}    static func ${camel(o.operationId)}(${takes.join(', ')}) -> Self {
        Self(${gives.join(', ')})
    }
}
`
}

for (const o of Object.values(paths).flatMap((methods) => Object.values(methods))) {
  sends(answerOf(o.requestBody?.content))
}
// Known without the server, for what is downloaded.
for (const name of ['Account', 'EpisodeCard', 'Profile', 'Title']) sends({ $ref: name })

const operations = Object.entries(paths).flatMap(([path, methods]) =>
  Object.entries(methods)
    // Files, which are not asked for through this client.
    .filter(([, o]) => o.operationId !== 'picture')
    .map(([method, o]) => operation(path, method, o)),
)

writeFileSync(
  to,
  `// Written by packages/api/generate-swift.ts from openapi.json. Do not edit: run \`pnpm api\`.
// swift-format-ignore-file

import Foundation

${operations.join('\n')}
${Object.entries(components.schemas).map(declaration).join('\n')}`,
)
