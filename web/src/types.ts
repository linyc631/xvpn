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
  note?: string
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
export type DayPoint = {
  date: string
  bytes: number | null
  available: boolean
  partial: boolean
  current: boolean
}
export type DashboardUser = {
  id: number
  username: string
  enabled: boolean
  expires_at: string | null
  quota: number
  used: number
  state: 'active' | 'disabled' | 'expired' | 'exhausted'
  state_label: string
  quota_ratio: number | null
  unlimited: boolean
}
export type DashboardAttention = {
  kind: string
  level: 'warn' | 'bad' | 'muted'
  id?: number
  username?: string
  text: string
}
export type Dashboard = {
  generated_at: string
  timezone: string
  clock: string
  node: { label: string; enabled: boolean }
  status: { online: boolean; sync: boolean; heartbeat: number }
  users: {
    total: number
    active: number
    disabled: number
    expired: number
    exhausted: number
    unlimited: number
    limited: number
    expiring_7d: number
    expiring_30d: number
    quota_high: number
  }
  lifetime_used: number
  traffic: {
    started_at: string
    current_month: MonthPoint
    months: MonthPoint[]
    today: {
      date: string
      bytes: number | null
      available: boolean
      partial: boolean
      hours: HourPoint[]
    }
    days: DayPoint[]
    removed_month_bytes?: number
    removed_today_bytes?: number
  }
  top_month: TrafficUser[]
  top_today: TrafficUser[]
  quota_watch: DashboardUser[]
  expiry_watch: DashboardUser[]
  attention: DashboardAttention[]
  attention_count: number
  logs: { actor: string; subject: string; action: string; at: string }[]
  notes: string[]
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
