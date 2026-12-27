import type { ReactNode } from 'react'
import { BrandMark } from './brand-mark'

/** The page of someone who is not in yet: the brand, then one panel. */
export function EntryLayout({ title, hint, children }: { title: string; hint?: string; children: ReactNode }) {
  return (
    <main className="welcome">
      <div className="brand">
        <BrandMark />
        <span>Canapp</span>
      </div>
      <div className="welcome-panel">
        <h1>{title}</h1>
        {hint && <p className="quiet">{hint}</p>}
        {children}
      </div>
    </main>
  )
}
