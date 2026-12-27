import '@fontsource-variable/onest/index.css'
import './tokens.css'
import './base.css'
import './sheet.css'
import './screens.css'
import './settings.css'
import './player.css'
import { QueryClientProvider } from '@tanstack/react-query'
import { createRoot } from 'react-dom/client'
import { createBrowserRouter, RouterProvider } from 'react-router'
import { client } from './api'
import { Doors, Shell } from './shell'
import { Administration } from './screens/admin'
import { ChannelPage } from './screens/channel'
import { Browse } from './screens/browse'
import { Home } from './screens/home'
import { Live } from './screens/live'
import { PlatformPage } from './screens/platform'
import { loadPlayer } from './player'
import { NotFound, Oops } from './parts'
import { Search } from './screens/search'
import { Settings } from './screens/settings'
import { TitlePage } from './screens/title'

/** Swiping back on an iPhone already moves the page: the poster does not travel
    on top of that. Before the router, which acts on the same event. */
window.addEventListener('popstate', (e) => {
  if (!e.hasUAVisualTransition) return
  document.documentElement.toggleAttribute('data-swiped', true)
  setTimeout(() => document.documentElement.toggleAttribute('data-swiped', false), 600)
})

const router = createBrowserRouter([
  {
    element: <Doors />,
    errorElement: <Oops />,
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

createRoot(document.getElementById('root')!).render(
  <QueryClientProvider client={client}>
    <RouterProvider router={router} />
  </QueryClientProvider>,
)
