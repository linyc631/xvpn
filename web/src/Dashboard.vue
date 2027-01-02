<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import BarChart from './BarChart.vue'
import type { Dashboard } from './types'

const emit = defineEmits<{
  users: []
  stats: [id?: number]
  node: []
}>()

const board = ref<Dashboard>()
const err = ref('')
const loading = ref(false)
const now = ref(Date.now())
const rank = ref<'month' | 'today'>('month')
const names: Record<string, string> = {
  create: '创建用户',
  edit: '编辑用户',
  node: '节点设置',
  password: '修改密码',
  reset_password: '重设密码',
  reset: '清零流量',
  delete: '删除用户',
  rotate: '重置订阅',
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
const compact = (n: number) =>
  n >= 1073741824
    ? (n / 1073741824).toFixed(n >= 10 * 1073741824 ? 0 : 1) + 'G'
    : n >= 1048576
      ? (n / 1048576).toFixed(n >= 10 * 1048576 ? 0 : 1) + 'M'
      : n >= 1024
        ? Math.round(n / 1024) + 'K'
        : String(n)
const clock = computed(() =>
  new Date(now.value).toLocaleString('zh-CN', {
    timeZone: 'Asia/Shanghai',
    hour12: false,
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
    weekday: 'short',
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
  }),
)
const started = computed(() =>
  board.value
    ? new Date(board.value.traffic.started_at).toLocaleString('zh-CN', {
        timeZone: 'Asia/Shanghai',
        hour12: false,
        year: 'numeric',
        month: '2-digit',
        day: '2-digit',
        hour: '2-digit',
        minute: '2-digit',
      })
    : '',
)
const nodeText = computed(() => {
  if (!board.value) return '读取中'
  if (!board.value.node.enabled) return '节点暂停'
  return board.value.status.online ? '节点在线' : '等待同步'
})
const nodeOff = computed(
  () => !board.value || !board.value.node.enabled || !board.value.status.online,
)
const heartbeat = computed(() =>
  board.value?.status.heartbeat
    ? new Date(board.value.status.heartbeat * 1000).toLocaleTimeString('zh-CN', {
        timeZone: 'Asia/Shanghai',
        hour12: false,
      })
    : '暂无',
)
const monthItems = computed(() =>
  (board.value?.traffic.months || []).map((m) => ({
    key: m.month,
    label: Number(m.month.slice(5)) + '月',
    value: m.bytes,
    partial: m.partial,
    hint: !m.available
      ? m.month + ' 无分月记录，无法还原'
      : m.month + ' · ' + bytes(m.bytes || 0) + (m.partial ? ' · 不完整区间' : ''),
  })),
)
const hourItems = computed(() =>
  (board.value?.traffic.today.hours || []).map((h) => ({
    key: String(h.hour),
    label: String(h.hour).padStart(2, '0'),
    value: h.bytes,
    partial: h.partial,
    hint: h.future
      ? h.hour + ' 时尚未开始'
      : !h.available
        ? h.hour + ' 时无记录，无法还原'
        : String(h.hour).padStart(2, '0') + ':00 · ' + bytes(h.bytes || 0),
  })),
)
const dayItems = computed(() =>
  (board.value?.traffic.days || []).map((d) => ({
    key: d.date,
    label: d.date.slice(8) + '日',
    value: d.bytes,
    partial: d.partial,
    hint: !d.available
      ? d.date + ' 无分日记录，无法还原'
      : d.date + ' · ' + bytes(d.bytes || 0) + (d.partial ? ' · 不完整区间' : ''),
  })),
)
const ranked = computed(() =>
  rank.value === 'today' ? board.value?.top_today || [] : board.value?.top_month || [],
)
const rankPeak = computed(() =>
  Math.max(1, ...ranked.value.map((u) => (rank.value === 'today' ? u.today_bytes : u.month_bytes))),
)
const donut = computed(() => {
  const u = board.value?.users
  if (!u || !u.total) return 'conic-gradient(#2a2e40 0 100%)'
  const parts = [
    ['#34d399', u.active],
    ['#9aa0b8', u.disabled],
    ['#f5c16c', u.expired],
    ['#fb7185', u.exhausted],
  ] as const
  let at = 0
  const stops: string[] = []
  for (const [color, n] of parts) {
    const next = at + (n / u.total) * 100
    stops.push(`${color} ${at}% ${next}%`)
    at = next
  }
  return `conic-gradient(${stops.join(',')})`
})
function rankBytes(u: { month_bytes: number; today_bytes: number }) {
  return rank.value === 'today' ? u.today_bytes : u.month_bytes
}
function tone(u: { state: string; quota_ratio: number | null }) {
  if (u.state === 'exhausted') return 'bad'
  if (u.state === 'expired') return 'warn'
  if (u.state === 'disabled') return 'muted'
  if ((u.quota_ratio || 0) >= 0.7) return 'warn'
  return 'ok'
}
function date(v: string | null) {
  return v ? new Date(v).toLocaleString('zh-CN', { timeZone: 'Asia/Shanghai', hour12: false }) : '长期有效'
}
async function load() {
  loading.value = true
  err.value = ''
  try {
    const r = await fetch('/api/dashboard', { headers: { 'X-XVPN': '1' } })
    if (r.status === 401) throw Error('请重新登录')
    if (!r.ok) throw Error((await r.json().catch(() => null))?.error || '无法读取运行总览')
    board.value = await r.json()
  } catch (e) {
    err.value = (e as Error).message
  } finally {
    loading.value = false
  }
}
async function fullscreen() {
  const root = document.documentElement
  if (document.fullscreenElement) await document.exitFullscreen()
  else await root.requestFullscreen()
}
onMounted(load)
const tick = window.setInterval(() => {
  now.value = Date.now()
}, 1000)
onUnmounted(() => clearInterval(tick))
defineExpose({ load })
</script>
<template>
  <section class="board">
    <header class="board-head">
      <div>
        <span class="eyebrow">XVPN / CONTROL</span>
        <h2>运行总览</h2>
        <small>北京时间 · 数据每 15 秒刷新 · 采集起点 {{ started || '读取中' }}</small>
      </div>
      <div class="board-clock">
        <strong>{{ clock }}</strong>
        <span class="pill" :class="nodeOff ? 'warn' : 'ok'"><b></b>{{ nodeText }}</span>
      </div>
      <div class="board-actions">
        <button class="light" type="button" @click="fullscreen">全屏看板</button>
        <button class="light" type="button" :disabled="loading" @click="load">↻ 刷新</button>
      </div>
    </header>
    <p v-if="err" class="error">{{ err }}</p>
    <p v-else-if="loading && !board">正在读取运行总览…</p>
    <template v-if="board">
      <div class="kpis">
        <article class="kpi primary">
          <small>{{ board.node.label }}</small>
          <strong
            ><b class="dot" :class="{ off: nodeOff }"></b>{{ nodeText }}</strong
          >
          <span>最近心跳 {{ heartbeat }}</span>
          <button class="text" type="button" @click="emit('node')">节点设置</button>
        </article>
        <article class="kpi">
          <small>账号</small>
          <strong>{{ board.users.total }}</strong>
          <span>正常 {{ board.users.active }} · 停用 {{ board.users.disabled }}</span>
          <button class="text" type="button" @click="emit('users')">用户管理</button>
        </article>
        <article class="kpi">
          <small>今日流量</small>
          <strong>{{
            board.traffic.today.bytes == null ? '无法还原' : bytes(board.traffic.today.bytes)
          }}</strong>
          <span
            >{{ board.traffic.today.date
            }}{{ board.traffic.today.partial ? ' · 从采集开始后计' : ' · 按小时累计' }}</span
          >
        </article>
        <article class="kpi">
          <small>当月流量</small>
          <strong>{{
            board.traffic.current_month.bytes == null
              ? '无法还原'
              : bytes(board.traffic.current_month.bytes)
          }}</strong>
          <span
            >{{ board.traffic.current_month.month
            }}{{ board.traffic.current_month.partial ? ' · 本月尚未结束或不完整' : '' }}</span
          >
        </article>
        <article class="kpi">
          <small>累计用量</small>
          <strong>{{ bytes(board.lifetime_used) }}</strong>
          <span>当前账号 used 合计 · 不限量 {{ board.users.unlimited }}</span>
        </article>
        <article class="kpi" :class="{ alert: board.attention_count }">
          <small>需关注</small>
          <strong>{{ board.attention_count }}</strong>
          <span
            >到期 {{ board.users.expired }} · 用尽 {{ board.users.exhausted }} · 7 日内
            {{ board.users.expiring_7d }}</span
          >
        </article>
      </div>

      <div class="board-grid">
        <article class="tile wide">
          <div class="tile-head">
            <h3>今日分时流量</h3>
            <small>Asia/Shanghai 0–23 时 · 无法还原显示为 —</small>
          </div>
          <BarChart :items="hourItems" :format="compact" dense />
        </article>
        <article class="tile">
          <div class="tile-head">
            <h3>账号状态</h3>
            <small>按停用、到期、用尽、正常依次判定</small>
          </div>
          <div class="donut-wrap">
            <div class="donut" :style="{ background: donut }">
              <i
                ><b>{{ board.users.total }}</b
                ><span>账号</span></i
              >
            </div>
            <ul class="legend">
              <li><b class="ok"></b>正常 {{ board.users.active }}</li>
              <li><b class="muted"></b>已停用 {{ board.users.disabled }}</li>
              <li><b class="warn"></b>已到期 {{ board.users.expired }}</li>
              <li><b class="bad"></b>已用尽 {{ board.users.exhausted }}</li>
            </ul>
          </div>
        </article>
        <article class="tile">
          <div class="tile-head">
            <h3>近 12 个月</h3>
            <small>灰色短柱表示采集开始前，历史无法还原</small>
          </div>
          <BarChart :items="monthItems" :format="compact" />
        </article>
        <article class="tile">
          <div class="tile-head">
            <h3>用量排行</h3>
            <div class="seg">
              <button type="button" :class="{ active: rank === 'month' }" @click="rank = 'month'">
                当月
              </button>
              <button type="button" :class="{ active: rank === 'today' }" @click="rank = 'today'">
                今日
              </button>
            </div>
          </div>
          <ol v-if="ranked.length" class="rank">
            <li v-for="(u, i) in ranked" :key="u.id">
              <em>{{ i + 1 }}</em>
              <div>
                <div class="rank-top">
                  <button class="text" type="button" @click="emit('stats', u.id)">{{ u.username }}</button>
                  <span>{{ bytes(rankBytes(u)) }}</span>
                </div>
                <i :style="{ width: (rankBytes(u) / rankPeak) * 100 + '%' }"></i>
              </div>
            </li>
          </ol>
          <p v-else class="empty">暂无用户用量。</p>
          <p v-if="board.traffic.removed_month_bytes" class="note">
            已删除账号本月仍计入合计 {{ bytes(board.traffic.removed_month_bytes) }}。
          </p>
        </article>
        <article class="tile">
          <div class="tile-head">
            <h3>近 14 日用量</h3>
            <small>由小时桶汇总 · 采集开始前无法还原</small>
          </div>
          <BarChart :items="dayItems" :format="compact" />
        </article>
        <article class="tile">
          <div class="tile-head">
            <h3>配额压力</h3>
            <small>仅统计有限额账号 · 不限量 {{ board.users.unlimited }}</small>
          </div>
          <ul v-if="board.quota_watch.length" class="watch">
            <li v-for="u in board.quota_watch" :key="u.id">
              <div class="rank-top">
                <span>{{ u.username }}</span>
                <span class="pill" :class="tone(u)"><b></b>{{ u.state_label }}</span>
              </div>
              <small>{{ bytes(u.used) }} / {{ bytes(u.quota) }}</small>
              <em class="meter"
                ><i :style="{ width: Math.min(100, (u.quota_ratio || 0) * 100) + '%' }"></i
              ></em>
            </li>
          </ul>
          <p v-else class="empty">当前没有限额账号。</p>
        </article>
        <article class="tile">
          <div class="tile-head">
            <h3>到期关注</h3>
            <small>已到期或 30 天内到期</small>
          </div>
          <ul v-if="board.expiry_watch.length" class="watch">
            <li v-for="u in board.expiry_watch" :key="u.id">
              <div class="rank-top">
                <span>{{ u.username }}</span>
                <span class="pill" :class="tone(u)"><b></b>{{ u.state_label }}</span>
              </div>
              <small>{{ date(u.expires_at) }}</small>
            </li>
          </ul>
          <p v-else class="empty">近 30 天没有到期账号。</p>
        </article>
        <article class="tile">
          <div class="tile-head">
            <h3>需关注事项</h3>
            <small>{{ board.attention.length }} 条</small>
          </div>
          <ul v-if="board.attention.length" class="watch alerts">
            <li v-for="(a, i) in board.attention.slice(0, 10)" :key="i">
              <span class="pill" :class="a.level === 'bad' ? 'bad' : a.level === 'warn' ? 'warn' : 'muted'"
                ><b></b>{{ a.level === 'bad' ? '紧急' : a.level === 'warn' ? '注意' : '记录' }}</span
              >
              <span>{{ a.text }}</span>
            </li>
          </ul>
          <p v-else class="empty">当前没有需要处理的事项。</p>
        </article>
        <article class="tile wide">
          <div class="tile-head">
            <h3>最近操作</h3>
            <small>最近 12 条管理记录</small>
          </div>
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
                <tr v-for="l in board.logs" :key="l.at + l.action + l.subject">
                  <td>{{ new Date(l.at).toLocaleString('zh-CN', { timeZone: 'Asia/Shanghai', hour12: false }) }}</td>
                  <td>{{ l.actor }}</td>
                  <td>{{ names[l.action] || l.action }}</td>
                  <td>{{ l.subject }}</td>
                </tr>
              </tbody>
            </table>
          </div>
          <p v-if="!board.logs.length" class="empty">暂无操作记录。</p>
        </article>
      </div>
      <footer class="board-note">
        <p v-for="n in board.notes" :key="n">{{ n }}</p>
      </footer>
    </template>
  </section>
</template>
