import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import './index.css'
import App from './App.tsx'
import { ApiError } from './api/client.ts'
import { installGlobalErrorReporters } from './utils/reportError.ts'
import { LayoutProvider } from './context/LayoutContext.tsx'

// Capture window.onerror + unhandledrejection and forward to the backend
// /api/client-errors endpoint. ErrorBoundary handles render-time errors;
// these handle async/event-handler errors React doesn't see.
installGlobalErrorReporters();

// Centralised query defaults. Tuned for a chat-like app where:
//  - Most data is "shared but cheap to refetch" (threads, posts, members).
//  - Window-focus refetch is annoying when the user is typing a reply.
//  - 4xx errors are deterministic — no point retrying a 401 or 403.
const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      staleTime: 30_000,         // treat data fresh for 30s — kills duplicate refetches across pages
      gcTime: 5 * 60_000,        // keep cache around 5min after unmount so back-nav is instant
      refetchOnWindowFocus: false,
      refetchOnReconnect: 'always',
      retry: (failureCount, error) => {
        if (error instanceof ApiError && error.status >= 400 && error.status < 500) return false;
        return failureCount < 2;
      },
    },
    mutations: {
      retry: 0,
    },
  },
})

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <QueryClientProvider client={queryClient}>
      <LayoutProvider>
        <App />
      </LayoutProvider>
    </QueryClientProvider>
  </StrictMode>,
)
