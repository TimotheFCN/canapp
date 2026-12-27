import { createBrowserRouter } from 'react-router'
import { loadPlayer } from '../features/player'
import { Administration } from '../pages/admin'
import { Browse } from '../pages/browse'
import { ChannelPage } from '../pages/channel'
import { Home } from '../pages/home'
import { Live } from '../pages/live'
import { NotFound } from '../pages/not-found'
import { PlatformPage } from '../pages/platform'
import { Search } from '../pages/search'
import { Settings } from '../pages/settings'
import { TitlePage } from '../pages/title'
import { AuthGate } from './auth-gate'
import { Shell } from './shell'

/** Swiping back on an iPhone already moves the page: the poster does not travel
    on top of that. Before the router, which acts on the same event. */
window.addEventListener('popstate', (e) => {
  if (!e.hasUAVisualTransition) return
  document.documentElement.toggleAttribute('data-swiped', true)
  setTimeout(() => document.documentElement.toggleAttribute('data-swiped', false), 600)
})

export const router = createBrowserRouter([
  {
    element: <AuthGate />,
    errorElement: <ErrorPage />,
    children: [
      {
        element: <Shell />,
        children: [
          { path: '/', element: <Home /> },
          { path: '/live', element: <Live /> },
          { path: '/channel/:id', element: <ChannelPage /> },
          { path: '/films', element: <Browse key="movie" kind="movie" /> },
          { path: '/series', element: <Browse key="series" kind="series" /> },
          { path: '/search', element: <Search /> },
          { path: '/title/:id', element: <TitlePage /> },
          { path: '/platform/:id', element: <PlatformPage /> },
          { path: '/settings', element: <Settings /> },
          { path: '/admin', element: <Administration /> },
          { path: '*', element: <NotFound /> },
        ],
      },
      { path: '/play/:id', lazy: async () => ({ Component: (await loadPlayer()).Player }) },
    ],
  },
])

/** Outside of everything, so without the chosen language. */
function ErrorPage() {
  return (
    <div className="message">
      <h2>Canapp</h2>
      <button className="button main" onClick={() => location.assign('/')}>
        Recharger / Reload
      </button>
    </div>
  )
}
