/** The time, for everything that is compared with a TV guide. */

/** How far this device's clock is behind the server's. */
let behind = 0

/** Each answer of the server says what time it is there, to the second. Only a
    clock that is really wrong is corrected. */
export function serverSays(date: string | null) {
  const difference = Date.parse(date ?? '') / 1000 + 0.5 - Date.now() / 1000
  if (!Number.isNaN(difference)) behind = Math.abs(difference) > 3 ? difference : 0
}

/** Now, in Unix seconds. */
export const present = () => Date.now() / 1000 + behind
