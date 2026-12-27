import { createContext, useContext } from 'react'
import type { Account, Profile } from '../api'

/** Who is in: the account of this device and the profile chosen on it. */
export interface Session {
  account: Account
  profile: Profile
  /** Back to "Who is watching?". Only shared accounts ask. */
  leave: () => void
}

export const SessionContext = createContext<Session | null>(null)

export function useSession(): Session {
  const session = useContext(SessionContext)
  if (!session) throw new Error('used before a profile is chosen')
  return session
}
