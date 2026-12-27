import type { ReactNode } from 'react'

/** One icon becomes another. `of` names the one that is shown. */
export function Swap({ of, children }: { of: string; children: ReactNode }) {
  return (
    <span className="swap-icon">
      <span key={of}>{children}</span>
    </span>
  )
}
