<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import BarChart from './BarChart.vue'
import type { TrafficStats, User } from './types'
const props = defineProps<{ users: User[]; selected: number }>()
const emit = defineEmits<{ select: [id: number] }>()
const stats = ref<TrafficStats>()
const err = ref('')
const loading = ref(false)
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
const started = computed(() =>
  stats.value
    ? new Date(stats.value.started_at).toLocaleString('zh-CN', {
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
const monthItems = computed(() =>
  (stats.value?.months || []).map((m) => ({
    key: m.month,
    label: Number(m.month.slice(5)) + '月',
    value: m.bytes,
    partial: m.partial,
    hint: !m.available
      ? m.month + ' 无分月记录，无法还原'
      : m.month +
        ' · ' +
        bytes(m.bytes || 0) +
        (m.partial ? (m.current ? ' · 本月尚未结束' : ' · 采集开始当月，数据不完整') : ''),
  })),
)
const hourItems = computed(() =>
  (stats.value?.today.hours || []).map((h) => ({
    key: String(h.hour),
    label: String(h.hour).padStart(2, '0'),
    value: h.bytes,
    partial: h.partial,
    hint: h.future
      ? h.hour + ' 时尚未开始'
      : !h.available
        ? h.hour + ' 时无记录，无法还原'
        : String(h.hour).padStart(2, '0') +
          ':00 · ' +
          bytes(h.bytes || 0) +
          (h.partial ? ' · 采集开始后的不完整小时' : ''),
  })),
)
const scopeName = computed(() =>
  stats.value?.scope.kind === 'user' ? stats.value.scope.username : '全部用户',
)
async function load() {
  loading.value = true
  err.value = ''
  try {
    const path = props.selected ? '/api/stats/' + props.selected : '/api/stats'
    const r = await fetch(path, { headers: { 'X-XVPN': '1' } })
    if (r.status === 401) throw Error('请重新登录')
    if (!r.ok) throw Error((await r.json().catch(() => null))?.error || '无法读取流量统计')
    stats.value = await r.json()
  } catch (e) {
    err.value = (e as Error).message
  } finally {
    loading.value = false
  }
}
onMounted(load)
watch(() => props.selected, load)
defineExpose({ load })
</script>
<template>
  <section class="panel stats-panel">
    <div class="row">
      <h3>流量统计</h3>
      <span class="grow"></span>
      <label class="scope">
        查看范围
        <select :value="selected" @change="emit('select', Number(($event.target as HTMLSelectElement).value))">
          <option :value="0">全部用户</option>
          <option v-for="u in users" :key="u.id" :value="u.id">{{ u.username }}</option>
        </select>
      </label>
    </div>
    <p class="note">
      按北京时间（Asia/Shanghai）划分自然月和自然日。当日曲线按小时汇总，内核仍每 5 秒采样一次。统计从
      {{ started || '本次升级' }} 起写入，更早的累计用量无法拆成月份或小时，图表中显示为「—」，不会用估算值填充。清零用量只重置配额计数，不会删除这些统计。
    </p>
    <p v-if="err" class="error">{{ err }}</p>
    <p v-else-if="loading && !stats">正在读取流量统计…</p>
    <template v-if="stats">
      <div class="stats inner">
        <section class="primary">
          <small>{{ scopeName }} · 当月用量</small>
          <h2>{{ stats.current_month.bytes == null ? '无法还原' : bytes(stats.current_month.bytes) }}</h2>
          <small
            >{{ stats.current_month.month
            }}{{ stats.current_month.partial ? ' · 含采集开始后的不完整区间或本月尚未结束' : '' }}</small
          >
        </section>
        <section>
          <small>{{ scopeName }} · 今日用量</small>
          <h2>{{ stats.today.bytes == null ? '无法还原' : bytes(stats.today.bytes) }}</h2>
          <small>{{ stats.today.date }}{{ stats.today.partial ? ' · 今日从采集开始后计' : ' · 按小时累计' }}</small>
        </section>
        <section>
          <small>记录起点</small>
          <h2 class="started">{{ started }}</h2>
          <small>时区 Asia/Shanghai · 粒度 1 小时</small>
        </section>
      </div>
      <h3>近 12 个月用量</h3>
      <p>柱高对应当月已记录流量。灰色短柱表示该月早于采集起点，历史无法还原。</p>
      <BarChart :items="monthItems" :format="compact" />
      <div class="table">
        <table>
          <thead>
            <tr>
              <th>月份</th>
              <th>用量</th>
              <th>说明</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="m in [...stats.months].reverse()" :key="m.month">
              <td>{{ m.month }}{{ m.current ? ' · 本月' : '' }}</td>
              <td>{{ m.bytes == null ? '—' : bytes(m.bytes) }}</td>
              <td>
                {{
                  !m.available
                    ? '无法还原'
                    : m.partial
                      ? m.current
                        ? '本月进行中'
                        : '当月不完整'
                      : '完整月份'
                }}
              </td>
            </tr>
          </tbody>
        </table>
      </div>
      <h3>今日分时用量</h3>
      <p>横轴为北京时间 0–23 时。尚未开始的小时和采集开始前的小时显示为「—」。</p>
      <BarChart :items="hourItems" :format="compact" dense />
      <div class="table">
        <table>
          <thead>
            <tr>
              <th>时段</th>
              <th>用量</th>
              <th>说明</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="h in stats.today.hours" :key="h.hour">
              <td>{{ String(h.hour).padStart(2, '0') }}:00</td>
              <td>{{ h.bytes == null ? '—' : bytes(h.bytes) }}</td>
              <td>
                {{
                  h.future
                    ? '尚未开始'
                    : !h.available
                      ? '无法还原'
                      : h.partial
                        ? '采集开始后的不完整小时'
                        : '已记录'
                }}
              </td>
            </tr>
          </tbody>
        </table>
      </div>
      <template v-if="stats.scope.kind === 'all'">
        <h3>用户当月用量</h3>
        <p v-if="stats.removed_month_bytes">
          已删除账号本月仍计入全部用户合计 {{ bytes(stats.removed_month_bytes) }}。
        </p>
        <div class="table">
          <table>
            <thead>
              <tr>
                <th>用户名</th>
                <th>当月用量</th>
                <th>今日用量</th>
                <th></th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="u in stats.users || []" :key="u.id">
                <td>{{ u.username }}</td>
                <td>{{ bytes(u.month_bytes) }}</td>
                <td>{{ bytes(u.today_bytes) }}</td>
                <td><button class="text" @click="emit('select', u.id)">查看</button></td>
              </tr>
            </tbody>
          </table>
        </div>
        <p v-if="!(stats.users || []).length" class="empty">暂无用户。</p>
      </template>
    </template>
  </section>
</template>
