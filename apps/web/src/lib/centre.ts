/** What is watched is what people look for first, often far down a list. */
export function centre(li: HTMLElement) {
  const list = li.closest('.player-list')
  if (list)
    list.scrollTop +=
      li.getBoundingClientRect().top - list.getBoundingClientRect().top - (list.clientHeight - li.offsetHeight) / 2
  else if (li.getBoundingClientRect().bottom > innerHeight) li.scrollIntoView({ block: 'center' })
}
