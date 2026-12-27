// The global styles, in the order of the cascade.
import '@fontsource-variable/onest/index.css'
import './styles/tokens.css'
import './styles/base.css'
import './styles/sheet.css'
import './styles/pages.css'
import './styles/settings.css'
import './styles/player.css'
import { QueryClientProvider } from '@tanstack/react-query'
import { createRoot } from 'react-dom/client'
import { RouterProvider } from 'react-router'
import { queryClient } from './api'
import { router } from './app/router'

createRoot(document.getElementById('root')!).render(
  <QueryClientProvider client={queryClient}>
    <RouterProvider router={router} />
  </QueryClientProvider>,
)
