export type RoutingMode = 'smart' | 'global'
export type Profile = {
  active: boolean
  mode: RoutingMode
  url: string
  uri: string
  host: string
  method: string
  port: number
  password: string
}
export type User = {
  id: number
  username: string
  enabled: boolean
  admin: boolean
  expires_at: string | null
  quota: number
  used: number
}
export type Summary = {
  me: User
  users: User[]
  profile: Profile
  node: { enabled: boolean; label: string }
  status: { online: boolean; sync: boolean; heartbeat: number }
  logs: { actor: string; subject: string; action: string; at: string }[]
}
