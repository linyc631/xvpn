<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import DashboardView from './Dashboard.vue'
import ProfileView from './Profile.vue'
import StatsView from './Stats.vue'
import type { Profile, RoutingMode, Summary, User } from './types'
const data = ref<Summary>(),
  ready = ref(false),
  busy = ref(false),
  err = ref(''),
  msg = ref('')
const username = ref(''),
  password = ref(''),
  filter = ref(''),
  tab = ref('数据看板'),
  modal = ref(''),
  current = ref<Profile>()
const adminPage = location.pathname === '/admin'
const pane = ref('overview')
const statsUser = ref(0)
const statsView = ref<{ load: () => Promise<void> }>()
const boardView = ref<{ load: () => Promise<void> }>()
const adminTabs = ['数据看板', '用户', '流量统计', '节点', '操作记录']
const locationHost = () => location.hostname
const label = ref(''),
  enabled = ref(true)
const form = ref({ id: 0, username: '', password: '', quota: 0, expires: '', enabled: true, note: '' })
const names: Record<string, string> = {
  create: '创建用户',
  edit: '编辑用户',
  node: '节点设置',
  password: '修改密码',
  reset_password: '重设密码',
  reset: '清零流量',
  delete: '删除用户',
  rotate: '重置订阅',
  profile: '订阅信息',
  note: '修改备注',
}
const bytes = (n: number) =>
  n >= 1073741824
    ? (n / 1073741824).toFixed(2) + ' GB'
    : n >= 1048576
      ? (n / 1048576).toFixed(1) + ' MB'
      : n >= 1024
        ? (n / 1024).toFixed(1) + ' KB'
        : n + ' B'
const date = (v: string | null) => (v ? new Date(v).toLocaleDateString('zh-CN') : '长期有效')
function state(u: User) {
  if (!u.enabled) return '已停用'
  if (u.expires_at && Date.parse(u.expires_at) <= Date.now()) return '已到期'
  if (u.quota > 0 && u.used >= u.quota) return '已用尽'
  return '正常'
}
const rows = computed(() =>
  (data.value?.users || []).filter((u) =>
    u.username.toLowerCase().includes(filter.value.trim().toLowerCase()),
  ),
)
const total = computed(() => (data.value?.users || []).reduce((n, u) => n + u.used, 0))
const initial = (name: string) => (name || '?').slice(0, 1).toUpperCase()
function tone(u: User) {
  const s = state(u)
  if (s === '正常') return 'ok'
  if (s === '已到期') return 'warn'
  if (s === '已用尽') return 'bad'
  return 'muted'
}
function usage(u: User) {
  if (!u.quota) return 18
  return Math.min(100, (u.used / u.quota) * 100)
}
function jump(id: string) {
  pane.value = id
  document.getElementById(id)?.scrollIntoView({ behavior: 'smooth', block: 'start' })
}
async function api<T>(path: string, body?: unknown): Promise<T> {
  const r = await fetch('/api/' + path, {
    method: body ? 'POST' : 'GET',
    headers: { 'Content-Type': 'application/json', 'X-XVPN': '1' },
    body: body ? JSON.stringify(body) : undefined,
  })
  if (r.status === 401 && path !== 'login') {
    data.value = undefined
    modal.value = ''
    throw Error('请重新登录')
  }
  if (!r.ok) throw Error((await r.json().catch(() => null))?.error || '操作未完成，请稍后重试')
  return r.json()
}
async function refresh() {
  data.value = await api<Summary>('summary')
  history.replaceState(null, '', data.value.me.admin ? '/admin' : '/')
  if (data.value.me.admin && tab.value === '流量统计') await statsView.value?.load()
  if (data.value.me.admin && tab.value === '数据看板') await boardView.value?.load()
}
async function run(task: () => Promise<void>) {
  if (busy.value) return
  busy.value = true
  err.value = ''
  msg.value = ''
  try {
    await task()
  } catch (e) {
    err.value = (e as Error).message
  } finally {
    busy.value = false
  }
}
onMounted(async () => {
  try {
    await refresh()
  } catch (e) {
    if ((e as Error).message !== '请重新登录') err.value = '暂时无法读取服务状态'
  } finally {
    ready.value = true
  }
})
let updating = false
// Only refresh idle, visible dashboards. Never overwrite an open edit or a newer login.
const timer = window.setInterval(async () => {
  const previous = data.value
  if (!previous || busy.value || modal.value || document.hidden || updating) return
  updating = true
  try {
    const latest = await api<Summary>('summary')
    if (!busy.value && !modal.value && previous === data.value) {
      data.value = latest
      if (latest.me.admin && tab.value === '流量统计') await statsView.value?.load()
      if (latest.me.admin && tab.value === '数据看板') await boardView.value?.load()
    }
  } catch {
    if (data.value) data.value.status.online = false
  } finally {
    updating = false
  }
}, 15000)
onUnmounted(() => clearInterval(timer))
function login() {
  run(async () => {
    await api('login', { username: username.value.trim(), password: password.value })
    password.value = ''
    await refresh()
  })
}
function close() {
  modal.value = ''
  current.value = undefined
  form.value.password = ''
  err.value = ''
}
function open(action: string, u?: User) {
  close()
  msg.value = ''
  const exp = u?.expires_at ? new Date(u.expires_at) : null
  form.value = {
    id: u?.id || 0,
    username: u?.username || '',
    password: '',
    quota: u ? u.quota / 1073741824 : 0,
    expires: exp
      ? new Date(exp.getTime() - exp.getTimezoneOffset() * 60000).toISOString().slice(0, 16)
      : '',
    enabled: u?.enabled ?? true,
    note: u?.note || '',
  }
  label.value = data.value!.node.label
  enabled.value = data.value!.node.enabled
  if (action === 'profile') {
    run(async () => {
      current.value = await api<Profile>('profile/' + u!.id)
      modal.value = 'profile'
    })
  } else modal.value = action
}
function save() {
  run(async () => {
    const f = form.value,
      action = modal.value
    const payload = {
      ...f,
      action,
      quota: Math.round(f.quota * 1073741824),
      expires_at: f.expires ? new Date(f.expires).toISOString() : null,
      enabled: action === 'node' ? enabled.value : f.enabled,
      label: label.value,
      note: f.note,
    }
    await api('manage', payload)
    close()
    if (action === 'password') {
      data.value = undefined
      msg.value = '密码已更新，请重新登录'
      return
    }
    msg.value =
      action === 'note' ? '备注已保存。' : names[action] + '成功。节点授权将在下一次同步时更新。'
    await refresh()
  })
}
function saveMode(mode: RoutingMode) {
  run(async () => {
    const result = await api<{ mode: RoutingMode }>('routing', { mode })
    if (!data.value) return
    data.value = { ...data.value, profile: { ...data.value.profile, mode: result.mode } }
    msg.value = '订阅默认模式已更新。请在客户端刷新原订阅，无需更换地址。'
  })
}
function logout() {
  run(async () => {
    await api('logout', {})
    location.reload()
  })
}
</script>
<template>
  <div v-if="!ready" class="center">正在读取服务状态…</div>
  <main v-else-if="!data" class="login">
    <div class="login-top">
      <div class="brand"><i></i>XVPN</div>
      <span class="kicker">XVPN / {{ adminPage ? 'ADMIN' : 'PORTAL' }}</span>
    </div>
    <div class="login-body">
      <form class="signin" @submit.prevent="login">
        <div class="signin-icon" :class="{ admin: adminPage }" aria-hidden="true">
          <svg v-if="adminPage" viewBox="0 0 24 24">
            <path
              d="M12 3.2 5 6.1v5.3c0 4.3 2.8 7.4 7 8.9 4.2-1.5 7-4.6 7-8.9V6.1L12 3.2Z"
              fill="none"
              stroke="currentColor"
              stroke-width="1.7"
            />
            <path d="m9.2 12 1.9 1.9 3.8-4" fill="none" stroke="currentColor" stroke-width="1.7" />
          </svg>
          <svg v-else viewBox="0 0 24 24">
            <circle cx="12" cy="8.2" r="3.1" fill="none" stroke="currentColor" stroke-width="1.7" />
            <path
              d="M5.6 18.4c.8-3 3.2-4.6 6.4-4.6s5.6 1.6 6.4 4.6"
              fill="none"
              stroke="currentColor"
              stroke-width="1.7"
              stroke-linecap="round"
            />
          </svg>
        </div>
        <span class="eyebrow">XVPN / {{ adminPage ? 'ADMIN' : 'PORTAL' }}</span>
        <h2>登录{{ adminPage ? '后台' : '账号' }}</h2>
        <label
          >用户名
          <span class="field">
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <circle cx="12" cy="8.2" r="3.1" fill="none" stroke="currentColor" stroke-width="1.7" />
              <path
                d="M5.6 18.4c.8-3 3.2-4.6 6.4-4.6s5.6 1.6 6.4 4.6"
                fill="none"
                stroke="currentColor"
                stroke-width="1.7"
                stroke-linecap="round"
              />
            </svg>
            <input
              v-model="username"
              autocomplete="username"
              placeholder="输入用户名"
              required
              maxlength="32"
            />
          </span>
        </label>
        <label
          >密码
          <span class="field">
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <rect
                x="6"
                y="11"
                width="12"
                height="9"
                rx="2"
                fill="none"
                stroke="currentColor"
                stroke-width="1.7"
              />
              <path
                d="M8.5 11V8.4a3.5 3.5 0 0 1 7 0V11"
                fill="none"
                stroke="currentColor"
                stroke-width="1.7"
              />
            </svg>
            <input
              v-model="password"
              type="password"
              autocomplete="current-password"
              placeholder="输入密码"
              required
              maxlength="128"
            />
          </span>
        </label>
        <p class="error" v-if="err">{{ err }}</p>
        <p v-if="msg">{{ msg }}</p>
        <button :disabled="busy">{{ busy ? '正在登录…' : '登录  →' }}</button>
        <small class="hint">{{
          adminPage ? '仅限授权管理员访问' : '如需开通账号或重设密码，请联系管理员'
        }}</small>
      </form>
      <section class="art">
        <div class="planet" aria-hidden="true">
          <i class="star s1"></i>
          <i class="star s2"></i>
          <i class="star s3"></i>
          <div class="orbit"></div>
          <div class="sphere"><b class="planet-logo"></b></div>
          <i class="sat a"></i>
          <i class="sat b"></i>
        </div>
        <div class="art-copy">
          <h1>{{ adminPage ? '管理控制台' : '个人连接中心' }}</h1>
          <p>{{ adminPage ? '管理账号、节点与访问权限' : '查看使用情况，配置你的设备' }}</p>
        </div>
      </section>
    </div>
  </main>
  <div v-else class="shell" :class="{ board: data.me.admin && tab === '数据看板' }">
    <aside class="sidebar">
      <div class="brand"><i></i>XVPN</div>
      <span class="tag">{{ data.me.admin ? '管理后台' : '个人中心' }}</span>
      <nav>
        <template v-if="data.me.admin">
          <button
            v-for="t in adminTabs"
            :key="t"
            :class="{ active: tab === t }"
            @click="tab = t"
          >
            <svg class="nav-ico" viewBox="0 0 24 24" aria-hidden="true">
              <template v-if="t === '数据看板'">
                <rect x="3.5" y="4.5" width="7.5" height="6.5" rx="1.4" fill="none" stroke="currentColor" stroke-width="1.7" />
                <rect x="13" y="4.5" width="7.5" height="6.5" rx="1.4" fill="none" stroke="currentColor" stroke-width="1.7" />
                <rect x="3.5" y="13" width="7.5" height="6.5" rx="1.4" fill="none" stroke="currentColor" stroke-width="1.7" />
                <rect x="13" y="13" width="7.5" height="6.5" rx="1.4" fill="none" stroke="currentColor" stroke-width="1.7" />
              </template>
              <template v-else-if="t === '用户'">
                <circle cx="12" cy="8.2" r="3.1" fill="none" stroke="currentColor" stroke-width="1.7" />
                <path
                  d="M5.6 18.4c.8-3 3.2-4.6 6.4-4.6s5.6 1.6 6.4 4.6"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="1.7"
                />
              </template>
              <template v-else-if="t === '流量统计'">
                <path d="M5 19V9M10 19V5M15 19v-7M20 19V8" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" />
              </template>
              <template v-else-if="t === '节点'">
                <rect x="4" y="5" width="16" height="12" rx="2" fill="none" stroke="currentColor" stroke-width="1.7" />
                <path d="M8 19h8" fill="none" stroke="currentColor" stroke-width="1.7" />
              </template>
              <template v-else>
                <circle cx="12" cy="12" r="7.2" fill="none" stroke="currentColor" stroke-width="1.7" />
                <path d="M12 8.2V12l2.6 1.8" fill="none" stroke="currentColor" stroke-width="1.7" />
              </template>
            </svg>
            {{ t }}
          </button>
        </template>
        <template v-else>
          <button :class="{ active: pane === 'overview' }" @click="jump('overview')">
            <svg class="nav-ico" viewBox="0 0 24 24" aria-hidden="true">
              <rect x="4" y="5" width="16" height="12" rx="2" fill="none" stroke="currentColor" stroke-width="1.7" />
              <path d="M8 19h8" fill="none" stroke="currentColor" stroke-width="1.7" />
            </svg>
            我的连接
          </button>
          <button :class="{ active: pane === 'devices' }" @click="jump('devices')">
            <svg class="nav-ico" viewBox="0 0 24 24" aria-hidden="true">
              <circle cx="7" cy="7" r="2.2" fill="none" stroke="currentColor" stroke-width="1.7" />
              <circle cx="17" cy="7" r="2.2" fill="none" stroke="currentColor" stroke-width="1.7" />
              <circle cx="12" cy="17" r="2.2" fill="none" stroke="currentColor" stroke-width="1.7" />
              <path d="M8.8 8.4 11 15M15.2 8.4 13 15" fill="none" stroke="currentColor" stroke-width="1.7" />
            </svg>
            设备与分流
          </button>
        </template>
      </nav>
      <div class="side-user">
        <div class="who">
          <i>{{ initial(data.me.username) }}</i>
          <strong>{{ data.me.username }}</strong>
        </div>
        <div class="side-actions">
          <button class="text" @click="open('password')">改密</button>
          <button class="text" @click="logout">退出</button>
        </div>
      </div>
    </aside>
    <div class="workspace">
      <header class="mobile-bar">
        <div class="mobile-brand">
          <div class="brand"><i></i>XVPN</div>
          <span class="tag">{{ data.me.admin ? '管理后台' : '个人中心' }}</span>
        </div>
        <div class="mobile-user">
          <strong>{{ data.me.username }}</strong>
          <button class="text" @click="open('password')">改密</button>
          <button class="text" @click="logout">退出</button>
        </div>
      </header>
      <nav v-if="data.me.admin" class="mobile-tabs">
        <button
          v-for="t in adminTabs"
          :key="t"
          :class="{ active: tab === t }"
          @click="tab = t"
        >
          {{ t }}
        </button>
      </nav>
      <main class="main">
        <div v-if="!(data.me.admin && tab === '数据看板')" class="row" id="overview">
          <h1>{{ data.me.admin ? '服务概览' : '我的连接' }}</h1>
          <span class="grow"></span
          ><button class="light" :disabled="busy" @click="run(refresh)">↻ 刷新</button>
        </div>
        <p v-if="!modal && (err || msg)" :class="{ error: err }">{{ err || msg }}</p>
        <div v-if="!(data.me.admin && tab === '数据看板')" class="stats">
          <section class="primary">
            <div class="stat-top">
              <small>{{ data.node.label }}</small>
              <span class="stat-ico" aria-hidden="true">
                <svg viewBox="0 0 24 24">
                  <rect x="4" y="5" width="16" height="12" rx="2" fill="none" stroke="currentColor" stroke-width="1.7" />
                  <path d="M8 19h8" fill="none" stroke="currentColor" stroke-width="1.7" />
                </svg>
              </span>
            </div>
            <h2>
              <b class="dot" :class="{ off: !data.status.online || !data.node.enabled }"></b
              >{{ !data.node.enabled ? '节点暂停' : data.status.online ? '节点在线' : '等待同步' }}
            </h2>
            <small
              >最近心跳　{{
                data.status.heartbeat
                  ? new Date(data.status.heartbeat * 1000).toLocaleTimeString()
                  : '暂无'
              }}</small
            >
          </section>
          <section>
            <div class="stat-top">
              <small>{{ data.me.admin ? '用户总数' : '已用流量' }}</small>
              <span class="stat-ico" aria-hidden="true">
                <svg v-if="data.me.admin" viewBox="0 0 24 24">
                  <circle cx="9" cy="9" r="2.4" fill="none" stroke="currentColor" stroke-width="1.7" />
                  <circle cx="16" cy="10" r="2" fill="none" stroke="currentColor" stroke-width="1.7" />
                  <path d="M4.8 18c.6-2.4 2.4-3.6 4.4-3.6s3.8 1.2 4.4 3.6" fill="none" stroke="currentColor" stroke-width="1.7" />
                </svg>
                <svg v-else viewBox="0 0 24 24">
                  <path d="M13 3 6 13h6l-1 8 7-10h-6l1-8Z" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linejoin="round" />
                </svg>
              </span>
            </div>
            <h2>{{ data.me.admin ? data.users.length : bytes(data.me.used) }}</h2>
            <small v-if="data.me.admin"
              >正常账号　{{ data.users.filter((u) => state(u) === '正常').length }}</small
            ><small v-else>{{ data.me.quota ? '限额 ' + bytes(data.me.quota) : '不限量' }}</small>
            <div v-if="!data.me.admin && data.me.quota" class="meter">
              <i :style="{ width: usage(data.me) + '%' }"></i>
            </div>
          </section>
          <section>
            <div class="stat-top">
              <small>{{ data.me.admin ? '用户累计流量' : '到期时间' }}</small>
              <span class="stat-ico" aria-hidden="true">
                <svg v-if="data.me.admin" viewBox="0 0 24 24">
                  <path d="M13 3 6 13h6l-1 8 7-10h-6l1-8Z" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linejoin="round" />
                </svg>
                <svg v-else viewBox="0 0 24 24">
                  <rect x="4" y="6" width="16" height="14" rx="2" fill="none" stroke="currentColor" stroke-width="1.7" />
                  <path d="M8 4v4M16 4v4M4 11h16" fill="none" stroke="currentColor" stroke-width="1.7" />
                </svg>
              </span>
            </div>
            <h2>{{ data.me.admin ? bytes(total) : date(data.me.expires_at) }}</h2>
            <small>{{ data.me.admin ? '当前账号用量合计' : state(data.me) }}</small>
          </section>
        </div>
        <template v-if="data.me.admin">
          <DashboardView
            v-if="tab === '数据看板'"
            ref="boardView"
            @users="tab = '用户'"
            @stats="
              (id) => {
                statsUser = id || 0
                tab = '流量统计'
              }
            "
            @node="tab = '节点'"
          />
          <section v-if="tab === '用户'" class="panel">
            <div class="row">
              <label class="search-wrap">
                <svg viewBox="0 0 24 24" aria-hidden="true">
                  <circle cx="11" cy="11" r="6.2" fill="none" stroke="currentColor" stroke-width="1.7" />
                  <path d="m16 16 4 4" fill="none" stroke="currentColor" stroke-width="1.7" />
                </svg>
                <input class="search" v-model="filter" placeholder="搜索用户名" />
              </label>
              <span class="grow"></span>
              <button @click="open('create')">＋ 新建用户</button>
            </div>
            <p class="table-hint">左右滑动可查看备注和操作。</p>
            <div class="table">
              <table class="user-table">
                <thead>
                  <tr>
                    <th>用户名</th>
                    <th>状态</th>
                    <th>已用 / 限额</th>
                    <th>到期日期</th>
                    <th>备注</th>
                    <th>操作</th>
                  </tr>
                </thead>
                <tbody>
                  <tr v-for="u in rows" :key="u.id">
                    <td>
                      <span class="who"
                        ><i>{{ initial(u.username) }}</i
                        >{{ u.username }}</span
                      >
                    </td>
                    <td>
                      <span class="pill" :class="tone(u)"><b></b>{{ state(u) }}</span>
                    </td>
                    <td>
                      <div class="usage" :class="tone(u)">
                        <span>{{ bytes(u.used) }} / {{ u.quota ? bytes(u.quota) : '不限' }}</span>
                        <em><i :style="{ width: usage(u) + '%' }"></i></em>
                      </div>
                    </td>
                    <td>{{ date(u.expires_at) }}</td>
                    <td class="note-cell">
                      <button
                        class="text note-btn"
                        type="button"
                        :title="u.note || '添加备注'"
                        @click="open('note', u)"
                      >
                        {{ u.note || '添加备注' }}
                      </button>
                    </td>
                    <td>
                      <button class="text" @click="open('profile', u)">订阅</button
                      ><button class="text" @click="open('edit', u)">编辑</button
                      ><button
                        class="text"
                        @click="
                          statsUser = u.id;
                          tab = '流量统计'
                        "
                      >
                        用量
                      </button>
                      <select
                        class="more"
                        aria-label="更多操作"
                        @change="
                          (e) => {
                            const t = e.target as HTMLSelectElement
                            open(t.value, u)
                            t.value = ''
                          }
                        "
                      >
                        <option value="" disabled selected>更多</option>
                        <option
                          v-for="a in ['rotate', 'reset', 'reset_password', 'delete']"
                          :key="a"
                          :value="a"
                        >
                          {{ names[a] }}
                        </option>
                      </select>
                    </td>
                  </tr>
                </tbody>
              </table>
            </div>
            <p v-if="!rows.length" class="empty">
              {{ filter ? '没有匹配的账号' : '暂无用户，点击「新建用户」开通第一个账号。' }}
            </p>
          </section>
          <StatsView
            v-if="tab === '流量统计'"
            ref="statsView"
            :users="data.users"
            :selected="statsUser"
            @select="statsUser = $event"
          />
          <section v-if="tab === '节点'" class="panel">
            <h3>{{ data.node.label }}</h3>
            <p>Shadowsocks · {{ locationHost() }} · 8388 TCP / UDP</p>
            <p>暂停节点会中断所有用户的连接，恢复后订阅可继续使用。</p>
            <button @click="open('node')">节点设置</button>
          </section>
          <section v-if="tab === '操作记录'" class="panel">
            <h3>最近 25 次操作</h3>
            <div class="table">
              <table>
                <thead>
                  <tr>
                    <th>时间</th>
                    <th>操作人</th>
                    <th>操作</th>
                    <th>对象</th>
                  </tr>
                </thead>
                <tbody>
                  <tr v-for="l in data.logs" :key="l.at">
                    <td>{{ new Date(l.at).toLocaleString() }}</td>
                    <td>{{ l.actor }}</td>
                    <td>{{ names[l.action] }}</td>
                    <td>{{ l.subject }}</td>
                  </tr>
                </tbody>
              </table>
            </div>
          </section>
        </template>
        <section v-else class="panel" id="devices">
          <h3>设备与分流</h3>
          <ProfileView :profile="data.profile" editable :busy="busy" @save-mode="saveMode" />
        </section>
      </main>
    </div>
    <div v-if="modal" class="overlay" @click.self="close">
      <section class="dialog" role="dialog" aria-modal="true">
        <div class="row">
          <h3>{{ names[modal] }} {{ form.username }}</h3>
          <span class="grow"></span><button class="text" aria-label="关闭" @click="close">✕</button>
        </div>
        <ProfileView v-if="current" :profile="current" />
        <form v-else @submit.prevent="save">
          <label v-if="modal === 'create'"
            >用户名<input
              v-model="form.username"
              required
              minlength="3"
              maxlength="32"
              placeholder="3–32 位英文、数字、点、横线或下划线"
          /></label>
          <label v-if="['password', 'reset_password', 'create'].includes(modal)"
            >新密码<input
              v-model="form.password"
              type="password"
              required
              minlength="12"
              maxlength="128"
              autocomplete="new-password"
              placeholder="至少 12 个字符"
          /></label>
          <template v-if="modal === 'create' || modal === 'edit'">
            <label
              >流量配额（GB，0 为不限）<input
                type="number"
                min="0"
                step="any"
                required
                v-model.number="form.quota"
            /></label>
            <label
              >到期时间（留空为长期有效）<input type="datetime-local" v-model="form.expires"
            /></label>
            <label v-if="modal === 'edit'"
              ><input type="checkbox" v-model="form.enabled" /> 启用此账号</label
            >
          </template>
          <label v-if="modal === 'note'"
            >备注（仅管理员可见，最多 200 字）<textarea
              v-model="form.note"
              maxlength="200"
              rows="4"
              placeholder="例如：办公室备用、已告知到期时间"
            ></textarea>
            <small>{{ form.note.trim().length }} / 200</small>
          </label>
          <template v-if="modal === 'node'"
            ><label>名称<input v-model="label" required maxlength="20" /></label
            ><label><input type="checkbox" v-model="enabled" /> 启用节点</label></template
          >
          <p v-if="modal === 'rotate'">旧订阅地址和旧节点密码都将失效，请重新分发。</p>
          <p v-if="modal === 'delete' || modal === 'reset'" class="error">
            确认{{ names[modal] }}？此操作不可撤销。
          </p>
          <p v-if="err" class="error">{{ err }}</p>
          <div class="row end">
            <button type="button" class="light" @click="close">取消</button
            ><button :disabled="busy">{{ busy ? '正在保存…' : '确认' }}</button>
          </div>
        </form>
      </section>
    </div>
  </div>
</template>
