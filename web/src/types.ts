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
export type MonthPoint = {
  month: string
  bytes: number | null
  available: boolean
  partial: boolean
  current: boolean
}
export type HourPoint = {
  hour: number
  bytes: number | null
  available: boolean
  partial: boolean
  future: boolean
}
export type TrafficUser = {
  id: number
  username: string
  month_bytes: number
  today_bytes: number
}
export type TrafficStats = {
  timezone: string
  granularity: string
  started_at: string
  scope: { kind: 'all' } | { kind: 'user'; id: number; username: string }
  current_month: MonthPoint
  months: MonthPoint[]
  today: {
    date: string
    bytes: number | null
    available: boolean
    partial: boolean
    hours: HourPoint[]
  }
  users?: TrafficUser[]
  removed_month_bytes?: number
  removed_today_bytes?: number
}
