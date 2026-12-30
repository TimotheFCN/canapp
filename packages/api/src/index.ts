import createClient, { type ClientOptions } from 'openapi-fetch'
import type { components, paths } from './schema'

export type { components, paths }
export type Schemas = components['schemas']

export type Account = Schemas['Account']
export type AccountCard = Schemas['AccountCard']
export type Channel = Schemas['Channel']
export type Device = Schemas['Device']
export type Episode = Schemas['EpisodeCard']
export type Featured = Schemas['Featured']
export type HomeRow = Schemas['Row']
export type Kind = Schemas['Kind']
export type NewProfile = Schemas['NewProfile']
export type NewSource = Schemas['NewSource']
export type Platform = Schemas['Platform']
export type Playing = Schemas['Playing']
export type PlayRequest = Schemas['Request']
export type Profile = Schemas['Profile']
export type Programme = Schemas['Programme']
export type Quality = Schemas['Quality']
export type Refusal = Schemas['Refusal']
export type Resume = Schemas['Resume']
export type Rights = Schemas['Rights']
export type Showing = Schemas['Showing']
export type Sort = Schemas['Sort']
export type Source = Schemas['Source']
export type Title = Schemas['Title']
export type Track = Schemas['Track']
export type Version = Schemas['Version']
export type Watch = Schemas['Watch']

export type ApiClient = ReturnType<typeof createApiClient>

/** A typed client for the Canapp server. In a browser served by it, `baseUrl` can stay empty. */
export const createApiClient = (options?: ClientOptions) => createClient<paths>(options)

/** The body of a successful answer. Any other answer throws its status code. */
export async function need<T>(answer: Promise<{ data?: T; response: Response }>): Promise<T> {
  const { data, response } = await answer
  if (!response.ok) throw new Error(`${response.status}`)
  return data as T
}
