import { createContext, useContext } from 'react'
import type { Account, Profile } from './api'
import type { Speech } from './i18n'

export interface Me {
  account: Account
  profile: Profile
  /** Back to "Who is watching?". Only shared accounts ask. */
  leave: () => void
}

export const MeContext = createContext<Me | null>(null)
export const SpeechContext = createContext<Speech | null>(null)

export function useMe(): Me {
  const me = useContext(MeContext)
  if (!me) throw new Error('used before a profile is chosen')
  return me
}

export function useSpeech(): Speech {
  const speech = useContext(SpeechContext)
  if (!speech) throw new Error('used outside of the app')
  return speech
}
