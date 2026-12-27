/** A poster under the mouse leans towards it and catches the light, like a
    card that one holds. Fingers and keyboards are left alone. */
export function leanToPointer(): () => void {
  if (!matchMedia('(hover: hover) and (pointer: fine) and (prefers-reduced-motion: no-preference)').matches)
    return () => {}
  let card: HTMLElement | undefined
  const rest = () => {
    if (card) for (const name of ['--lean-x', '--lean-y']) card.style.removeProperty(name)
    card = undefined
  }
  const move = (e: PointerEvent) => {
    const under = (e.target as Element).closest?.<HTMLElement>('.card') ?? undefined
    if (under !== card) rest()
    card = under
    if (!card) return
    const box = card.getBoundingClientRect()
    card.style.setProperty('--lean-x', ((e.clientX - box.left) / box.width - 0.5).toFixed(3))
    card.style.setProperty('--lean-y', (Math.min(1, (e.clientY - box.top) / box.height) - 0.5).toFixed(3))
  }
  document.addEventListener('pointermove', move, { passive: true })
  document.addEventListener('pointerleave', rest)
  return () => {
    document.removeEventListener('pointermove', move)
    document.removeEventListener('pointerleave', rest)
  }
}
