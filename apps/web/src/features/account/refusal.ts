import type { I18n } from '../../i18n'

/** Why a password was not accepted, in words. */
export function refusal(t: I18n, response: Response | undefined, wrong: string): string {
  if (response?.status === 403) return wrong
  if (response?.status === 422) return t.tooShort
  if (response?.status === 429) return t.waitFor(Number(response.headers.get('retry-after')) || 5)
  return `${t.wrong}. ${t.wrongHint}`
}
