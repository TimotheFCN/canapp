import { Check, ChevronsUpDown, X } from 'lucide-react'
import {
  createContext,
  useContext,
  useEffect,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent,
  type PointerEvent,
  type ReactNode,
  type RefObject,
} from 'react'
import { useI18n } from '../i18n'

const CloseContext = createContext<() => void>(() => {})
/** Closes the sheet around this, as its cross does. */
export const useCloseSheet = () => useContext(CloseContext)

/** Where a sheet comes from below, and can be pulled down. */
const FROM_BELOW = matchMedia('(max-width: 760px) and (min-height: 521px)')

const TOUCHED = matchMedia('(pointer: coarse)')

/** Beside the button that opens it: below if a few choices fit there. */
function beside(button: HTMLElement): CSSProperties {
  const [gap, edge] = [10, 14]
  const { left, right, top, bottom } = button.getBoundingClientRect()
  const { clientWidth: width, clientHeight: height } = document.documentElement
  const below = height - bottom
  const up = below < 300 && top > below
  // A line shows its value on the right.
  const end = left + right > width || right - left > 400
  return {
    '--room': `${(up ? top : below) - gap - edge}px`,
    '--origin': `${up ? 'bottom' : 'top'} ${end ? 'right' : 'left'}`,
    [up ? '--from-bottom' : '--from-top']: `${(up ? height - top : bottom) + gap}px`,
    [end ? '--from-right' : '--from-left']: `${Math.max(edge, end ? width - right : left)}px`,
  }
}

/** A question or a list over the page. Escape and the outside close it. With
    `from`, a menu that grows from this button. */
export function Sheet({
  title,
  close,
  from,
  wide,
  above,
  lines,
  children,
}: {
  title: string
  close: () => void
  from?: HTMLElement
  /** Of a menu, if not the usual width. */ wide?: string
  /** Stays there while the rest scrolls. */ above?: ReactNode
  /** Room for so many choices, however many are shown. */ lines?: number
  children: ReactNode
}) {
  const t = useI18n()
  const dialog = useRef<HTMLDialogElement>(null)
  const [place] = useState(() => from && beside(from))
  useEffect(() => {
    const d = dialog.current!
    d.showModal()
    const first = d.querySelector<HTMLElement>(from ? '[aria-pressed="true"]' : '[data-first]')
    // Safari draws a ring around what a finger never asked for: there, only a
    // field to type in takes the focus.
    const target = first && (first instanceof HTMLInputElement || !TOUCHED.matches) ? first : d
    target.focus({ preventScroll: true })
    const list = first?.closest('.sheet-in')
    if (first && list) list.scrollTop = first.offsetTop - list.clientHeight / 2
  }, [from])
  const leave = () => {
    const d = dialog.current
    if (!d || d.classList.contains('leaving')) return
    d.classList.add('leaving')
    const done = () => d.close()
    Promise.all(d.getAnimations().map((a) => a.finished)).then(done, done)
  }
  const pull = usePull(dialog, leave)
  return (
    <dialog
      ref={dialog}
      tabIndex={-1}
      className={from ? 'sheet menu' : 'sheet'}
      style={{ ...place, '--wide': wide, '--lines': lines }}
      aria-label={title}
      // React also hands over these events of a menu opened from this sheet.
      onClose={(e) => {
        if (e.target === dialog.current) close()
      }}
      onCancel={(e) => {
        if (e.target !== dialog.current) return
        e.preventDefault()
        leave()
      }}
      onClick={(e) => {
        if (e.target === dialog.current) leave()
      }}
    >
      <div className="sheet-top" {...pull}>
        <h2>{title}</h2>
        <button type="button" className="button round" onClick={leave} aria-label={t.close}>
          <X />
        </button>
      </div>
      {above}
      <CloseContext value={leave}>
        <div className="sheet-in">{children}</div>
      </CloseContext>
    </dialog>
  )
}

/** The top of a sheet follows the finger, down to where it closes. */
function usePull(dialogRef: RefObject<HTMLDialogElement | null>, leave: () => void) {
  const held = useRef<{ start: number; y: number; when: number; speed: number }>(undefined)
  const release = () => {
    const [d, h] = [dialogRef.current, held.current]
    held.current = undefined
    if (!d || !h) return
    const by = Math.max(0, h.y - h.start)
    if (by > d.offsetHeight * 0.35 || (by > 20 && h.speed > 0.5)) return leave()
    d.style.transform = ''
    d.animate(
      { transform: [`translateY(${by}px)`, 'none'] },
      { duration: 320, easing: 'cubic-bezier(0.2, 0.9, 0.25, 1)' },
    )
  }
  return {
    onPointerDown: (e: PointerEvent<HTMLElement>) => {
      if (!FROM_BELOW.matches || (e.target as Element).closest('button')) return
      e.currentTarget.setPointerCapture(e.pointerId)
      held.current = { start: e.clientY, y: e.clientY, when: e.timeStamp, speed: 0 }
    },
    onPointerMove: (e: PointerEvent<HTMLElement>) => {
      const h = held.current
      if (!h) return
      held.current = {
        start: h.start,
        y: e.clientY,
        when: e.timeStamp,
        speed: (e.clientY - h.y) / Math.max(1, e.timeStamp - h.when),
      }
      dialogRef.current!.style.transform = `translateY(${Math.max(0, e.clientY - h.start)}px)`
    },
    onPointerUp: release,
    onPointerCancel: release,
  }
}

export interface Option<T> {
  id: T
  text: string
  more?: string
}

/** One among several. Arrows move through them, as in any menu. */
export function Options<T>({ of, chosen, choose }: { of: Option<T>[]; chosen: T; choose: (id: T) => void }) {
  const move = (e: KeyboardEvent<HTMLUListElement>) => {
    const buttons = [...e.currentTarget.querySelectorAll('button')]
    const at = buttons.indexOf(document.activeElement as HTMLButtonElement)
    // Letters go to the next one that starts with it.
    const next =
      e.key === 'ArrowDown'
        ? buttons[at + 1]
        : e.key === 'ArrowUp'
          ? buttons[at - 1]
          : e.key.length === 1 && e.key !== ' '
            ? [...buttons.slice(at + 1), ...buttons].find((b) =>
                b.textContent.toLocaleLowerCase().startsWith(e.key.toLocaleLowerCase()),
              )
            : undefined
    if (!next) return
    e.preventDefault()
    next.focus()
  }
  return (
    <ul className="options" onKeyDown={move}>
      {of.map(({ id, text, more }) => (
        <li key={String(id)}>
          <button type="button" className="option" aria-pressed={id === chosen} onClick={() => choose(id)}>
            <span>{text}</span>
            {more && <span className="quiet">{more}</span>}
            {id === chosen && <Check aria-hidden="true" />}
          </button>
        </li>
      ))}
    </ul>
  )
}

/** Long enough to see the mark on what was chosen. */
const SEEN = 160

/** A menu for one choice, that closes once it is made. */
export function Menu<T>({
  title,
  from,
  close,
  of,
  chosen,
  choose,
  below,
}: {
  title: string
  from: HTMLElement
  close: () => void
  of: Option<T>[]
  chosen: T
  choose: (id: T) => void
  /** Rarely needed. */ below?: ReactNode
}) {
  return (
    <Sheet title={title} from={from} close={close}>
      <Once of={of} chosen={chosen} choose={choose} />
      {below}
    </Sheet>
  )
}

function Once<T>({ of, chosen, choose }: { of: Option<T>[]; chosen: T; choose: (id: T) => void }) {
  const leave = useCloseSheet()
  const [picked, setPicked] = useState({ id: chosen })
  return (
    <Options
      of={of}
      chosen={picked.id}
      choose={(id) => {
        setPicked({ id })
        choose(id)
        setTimeout(leave, SEEN)
      }}
    />
  )
}

/** Shows what is chosen, and opens the rest. */
export function Pick<T extends string>({
  label,
  of,
  value,
  choose,
}: {
  label: string
  of: Option<T>[]
  value: T
  choose: (id: T) => void
}) {
  const [from, setFrom] = useState<HTMLElement>()
  const text = of.find((o) => o.id === value)?.text ?? ''
  return (
    <>
      <button
        type="button"
        className="pick"
        aria-haspopup="dialog"
        aria-label={`${label}: ${text}`}
        onClick={(e) => setFrom(e.currentTarget)}
      >
        <span>{text}</span>
        <ChevronsUpDown aria-hidden="true" />
      </button>
      {from && (
        <Menu title={label} from={from} close={() => setFrom(undefined)} of={of} chosen={value} choose={choose} />
      )}
    </>
  )
}

/** The same in a form, under its name. */
export function PickField<T extends string>(props: {
  label: string
  hint?: string
  of: Option<T>[]
  value: T
  choose: (id: T) => void
}) {
  return (
    <div className="field">
      <span className="label" aria-hidden="true">
        {props.label}
      </span>
      <Pick {...props} />
      {props.hint && <span className="hint">{props.hint}</span>}
    </div>
  )
}

/** Asks before something that cannot be undone. */
export function Confirm({
  title,
  hint,
  button,
  yes,
  close,
}: {
  title: string
  hint: string
  button: string
  yes: () => Promise<void>
  close: () => void
}) {
  return (
    <Sheet title={title} close={close}>
      <Question hint={hint} button={button} yes={yes} />
    </Sheet>
  )
}

function Question({ hint, button, yes }: { hint: string; button: string; yes: () => Promise<void> }) {
  const t = useI18n()
  const leave = useCloseSheet()
  const [failed, setFailed] = useState(false)
  return (
    <>
      <p className="quiet">{hint}</p>
      {failed && (
        <p role="alert" className="alert">
          {t.wrong}. {t.wrongHint}
        </p>
      )}
      <div className="sheet-end">
        <button
          className="button danger"
          onClick={() => {
            setFailed(false)
            yes().catch(() => setFailed(true))
          }}
        >
          {button}
        </button>
        <button className="button" onClick={leave}>
          {t.cancel}
        </button>
      </div>
    </>
  )
}
