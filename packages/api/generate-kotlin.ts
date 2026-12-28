/** Writes the Android app's client: `node generate-kotlin.ts <openapi.json> <Api.kt>`. */
import { readFileSync, writeFileSync } from 'node:fs'

interface Schema {
  $ref?: string
  type?: string | string[]
  format?: string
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
if (!from || !to) throw new Error('usage: node generate-kotlin.ts <openapi.json> <Api.kt>')
const { paths, components } = JSON.parse(readFileSync(from, 'utf8')) as Description

const camel = (name: string) => name.replace(/[-_](\w)/g, (_, letter: string) => letter.toUpperCase())
const pascal = (name: string) => camel(`_${name}`)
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
      return 'Boolean'
    case 'number':
      return 'Double'
    case 'integer':
      return s.format === 'int64' ? 'Long' : 'Int'
    case 'array':
      return `List<${typeOf(s.items!)}>`
    case 'object':
      if (s.additionalProperties) return `Map<String, ${typeOf(s.additionalProperties)}>`
  }
  throw new Error(`no Kotlin type for ${JSON.stringify(s)}`)
}

function comment(text: string | undefined, indent = '') {
  if (!text) return ''
  const lines = text.split('\n').map((line) => line.trim())
  if (lines.length === 1) return `${indent}/** ${lines[0]} */\n`
  return `${indent}/**\n${lines.map((line) => `${indent} * ${line}\n`).join('')}${indent} */\n`
}

/** What may be left out has the value that this means. */
function property(name: string, s: Schema, required: boolean, indent: string) {
  const type = typeOf(s)
  const optional = { Boolean: ' = false' }[type] ?? (type.startsWith('List<') ? ' = emptyList()' : '? = null')
  const value = type.endsWith('?') ? ' = null' : required ? '' : optional
  const serial = camel(name) === name ? '' : `@SerialName("${name}") `
  return `${comment(s.description, indent)}${indent}${serial}val ${camel(name)}: ${type}${value},\n`
}

function fields(s: Schema): [string, Schema, boolean][] {
  if (s.$ref) return fields(components.schemas[nameOf(s.$ref)]!)
  if (s.allOf) return s.allOf.flatMap(fields)
  return Object.entries(s.properties ?? {}).map(([name, p]) => [name, p, s.required?.includes(name) ?? false])
}

function record(name: string, all: ReturnType<typeof fields>, indent = '', parent = '') {
  if (all.length === 0) return `${indent}data object ${name}${parent}\n`
  const inside = all.map(([field, p, required]) => property(field, p, required, `${indent}    `)).join('')
  return `${indent}data class ${name}(\n${inside}${indent})${parent}\n`
}

/** One of several, told apart by a field that has another word in each. */
function choice(name: string, s: Schema) {
  const all = s.oneOf!.map((one) => fields(one))
  const [tag] = all[0]!.find(([, p]) => p.enum?.length === 1)!
  const cases = s.oneOf!.map((one, i) => {
    const word = all[i]!.find(([field]) => field === tag)![1].enum![0]!
    const rest = all[i]!.filter(([field]) => field !== tag)
    const head = `${comment(one.description, '    ')}    @Serializable\n    @SerialName("${word}")\n`
    return head + record(pascal(word), rest, '    ', ` : ${name}`)
  })
  return `@Serializable\n@JsonClassDiscriminator("${tag}")\nsealed interface ${name} {\n${cases.join('\n')}}\n`
}

function declaration([name, s]: [string, Schema]) {
  const about = comment(s.description)
  if (s.oneOf) return about + choice(name, s)
  if (!s.enum) return `${about}@Serializable\n${record(name, fields(s))}`
  // In an address, there is no serializer to say it.
  const words = s.enum.map((word) => `    @SerialName("${word}") ${pascal(word)}("${word}"),\n`)
  return `${about}@Serializable\nenum class ${name}(val word: String) {\n${words.join('')}}\n`
}

const inAddress = (p: { name: string; required?: boolean; schema: Schema }) =>
  p.schema.$ref ? `${camel(p.name)}${p.required ? '' : '?'}.word` : camel(p.name)

const answerOf = (content: Content | undefined) => content?.['application/json']?.schema

function operation(path: string, method: string, o: Operation) {
  const good = Object.entries(o.responses).filter(([status]) => status.startsWith('2'))
  const answer = answerOf(good[0]![1].content)
  // Only the status tells some answers apart.
  const type = answer ? typeOf(answer) : good.length > 1 ? 'Int' : 'Unit'
  const body = answerOf(o.requestBody?.content)
  const all = o.parameters ?? []
  const query = all.filter((p) => p.in === 'query')
  const takes = [
    ...[...all]
      .sort((a, b) => Number(!!b.required) - Number(!!a.required))
      .map((p) => {
        const of = typeOf(p.schema)
        return `${camel(p.name)}: ${of.replace('?', '')}${p.required ? '' : '? = null'}`
      }),
    ...(body ? [`body: ${typeOf(body)}`] : []),
  ]
  const address = path.replace(/\{(\w+)\}/g, (_, name: string) => `\${segment(${camel(name)})}`)
  const gives = [
    `"${method.toUpperCase()}"`,
    `"${address}"`,
    ...(query.length > 0 ? [`query = listOf(${query.map((p) => `"${p.name}" to ${inAddress(p)}`).join(', ')})`] : []),
    ...(body ? ['body = encode(body)'] : []),
  ]
  const ask = { Unit: 'send', Int: 'status' }[type] ?? 'ask'
  const returns = type === 'Unit' ? '' : `: ${type}`
  return `${comment(o.description, '    ')}    suspend fun ${camel(o.operationId)}(${takes.join(', ')})${returns} =
        ${ask}(${gives.join(', ')})\n`
}

const operations = Object.entries(paths).flatMap(([path, methods]) =>
  Object.entries(methods)
    // Files, which are not asked for through this client.
    .filter(([, o]) => o.operationId !== 'picture')
    .map(([method, o]) => operation(path, method, o)),
)

writeFileSync(
  to,
  `// Written by packages/api/generate-kotlin.ts from openapi.json. Do not edit: run \`pnpm api\`.
@file:OptIn(ExperimentalSerializationApi::class)

package app.canapp.api

import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonClassDiscriminator

/** Every address of the server. An answer that is not a success throws a [Refused]. */
abstract class Api : Transport() {
${operations.join('\n')}}

${Object.entries(components.schemas).map(declaration).join('\n')}`,
)
