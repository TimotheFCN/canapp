/** Year, length and genres, separated by space only. */
export function Facts({ of }: { of: (string | number | null | undefined)[] }) {
  return (
    <p className="facts">
      {of.filter(Boolean).map((f) => (
        <span key={f}>{f}</span>
      ))}
    </p>
  )
}
