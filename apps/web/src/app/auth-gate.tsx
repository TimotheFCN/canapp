import { useQuery } from '@tanstack/react-query'
import { useEffect, useState } from 'react'
import { Outlet } from 'react-router'
import { api, queries, queryClient, type Account, type Profile } from '../api'
import { AmbientBackground } from '../components/ambient-background'
import { colourOf } from '../components/avatar'
import { Failed } from '../components/message'
import { PasswordPrompt } from '../features/account/password'
import { createI18n, deviceLanguage, I18nContext, isLanguage, useI18n } from '../i18n'
import { FirstProfile, WhoIsWatching } from '../pages/profiles'
import { Setup, SignIn } from '../pages/sign-in'
import { SessionContext } from './session'

const REMEMBERED = 'canapp.profile'
/** Of the lamp, while nobody is there. */
const LAMP = 'oklch(0.75 0.15 75)'

/** Finds out who is there before showing anything else: the first account to
    create, the sign-in, the choice of a profile, and then the app. */
export function AuthGate() {
  const door = useQuery(queries.door())
  const i18n = createI18n(deviceLanguage())
  if (door.data?.account) return <SignedIn account={door.data.account} key={door.data.account.id} />
  return (
    <I18nContext value={i18n}>
      <DocumentLanguage />
      <AmbientBackground colour={LAMP}>
        {door.isError ? (
          <Failed retry={() => void door.refetch()} />
        ) : !door.data ? null : door.data.state === 'new' ? (
          <Setup />
        ) : (
          <SignIn />
        )}
      </AmbientBackground>
    </I18nContext>
  )
}

/** Tells the browser which language it shows. */
function DocumentLanguage() {
  const { language } = useI18n()
  useEffect(() => {
    document.documentElement.lang = language
  }, [language])
  return null
}

function SignedIn({ account }: { account: Account }) {
  const profiles = useQuery(queries.profiles())
  const [id, setId] = useState(() => Number(localStorage.getItem(REMEMBERED)) || null)
  // Someone alone is not asked who they are.
  const only = profiles.data?.length === 1 ? profiles.data[0] : undefined
  const [asked, setAsked] = useState(false)
  const chosen = profiles.data?.find((p) => p.id === id) ?? (asked ? undefined : only)
  const profile = chosen?.locked ? undefined : chosen
  const language = profile?.language ?? deviceLanguage()
  const i18n = createI18n(isLanguage(language) ? language : 'en')

  const choose = (p: Profile | null) => {
    if (p) localStorage.setItem(REMEMBERED, String(p.id))
    else localStorage.removeItem(REMEMBERED)
    setAsked(!p)
    setId(p?.id ?? null)
  }
  const leave = async () => {
    // Before anyone can choose again, or a PIN would not be asked.
    if (profile?.pin) {
      await api.POST('/api/profiles/close').catch(() => {})
      await queryClient.invalidateQueries({ queryKey: ['profiles'] })
    }
    choose(null)
  }

  return (
    <I18nContext value={i18n}>
      <DocumentLanguage />
      <AmbientBackground colour={profile ? colourOf(profile) : LAMP}>
        {profiles.isError ? (
          <Failed retry={() => void profiles.refetch()} />
        ) : !profiles.data ? null : profiles.data.length === 0 ? (
          <FirstProfile account={account} done={choose} />
        ) : !profile ? (
          <WhoIsWatching account={account} profiles={profiles.data} choose={choose} />
        ) : (
          <SessionContext value={{ account, profile, leave: () => void leave() }}>
            <Outlet />
          </SessionContext>
        )}
        <PasswordPrompt account={account} />
      </AmbientBackground>
    </I18nContext>
  )
}
