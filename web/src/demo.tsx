import { useQuery } from '@tanstack/react-query'
import { api } from '@kubuno/sdk'

/**
 * Demo mode, as reported by the forms server (`GET /forms/settings`). The server
 * is the source of truth: the core hands it `KUBUNO_DEMO_MODE` when the whole
 * instance is a public demo. In the demo a form cannot call an external URL.
 */
export function useFormsDemo(): boolean {
  const { data } = useQuery({
    queryKey: ['forms-module-info'],
    queryFn: () => api.get<{ demo?: boolean }>('/forms/settings').then(r => r.data),
    staleTime: Infinity,
  })
  return data?.demo === true
}
