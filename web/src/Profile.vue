<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import QRCode from 'qrcode'
import type { Profile, RoutingMode } from './types'
const props = defineProps<{ profile: Profile; editable?: boolean; busy?: boolean }>()
const emit = defineEmits<{ saveMode: [mode: RoutingMode] }>()
const clients = [
  {
    name: 'Clash Verge Rev / FlClash',
    fmt: 'mihomo',
    ext: 'yaml',
    help: '导入订阅或 YAML 后选择「规则」。使用智能配置时，也可在客户端临时切换到「全局」并选中节点。',
  },
  {
    name: 'Shadowrocket · 小火箭',
    shadowrocket: true,
    fmt: 'base64',
    ext: 'txt',
    help: '首次添加节点时点「＋」，选择 Subscribe 并粘贴订阅地址。已有节点可直接保留。',
  },
  {
    name: 'v2rayN / v2rayNG',
    fmt: 'base64',
    ext: 'txt',
    help: '在订阅分组中添加地址并更新，也可从 TXT 复制节点链接。',
  },
  {
    name: 'Stash',
    fmt: 'stash',
    ext: 'yaml',
    help: '在配置页添加远程订阅或导入 YAML，选择「规则」模式。若规则下载失败，请先连接节点再更新。',
  },
  {
    name: 'sing-box',
    fmt: 'singbox',
    ext: 'json',
    help: '导入 JSON，或添加远程配置。此配置提供本地 7890 混合代理端口。',
  },
]
const idx = ref(/iPhone|iPad/.test(navigator.userAgent) ? 1 : 0)
const client = computed(() => clients[idx.value])
const mode = ref<RoutingMode>(props.profile.mode)
const smart = computed(() => mode.value === 'smart')
const nodesOnly = computed(() => client.value.fmt === 'base64')
const changed = computed(() => !nodesOnly.value && mode.value !== props.profile.mode)
const rulesUrl = computed(() => new URL('/rules/shadowrocket.conf', props.profile.url).href)
const link = computed(() => {
  const url = new URL(props.profile.url)
  url.searchParams.set('format', client.value.fmt)
  if (changed.value) url.searchParams.set('mode', mode.value)
  return url.href
})
const qr = ref(''),
  node = ref(''),
  message = ref(''),
  fallback = ref('')
watch([() => props.profile.mode, () => props.profile.url], () => {
  mode.value = props.profile.mode
})
watch(
  [link, () => props.profile.uri, idx, mode],
  async (_, __, onCleanup) => {
    let stale = false
    onCleanup(() => {
      stale = true
    })
    message.value = ''
    fallback.value = ''
    qr.value = ''
    node.value = ''
    if (!props.profile.active) return
    const [subscription, single] = await Promise.all(
      [link.value, props.profile.uri].map((value) =>
        QRCode.toDataURL(value, { width: 320, margin: 4 }),
      ),
    )
    if (!stale) {
      qr.value = subscription
      node.value = single
    }
  },
  { immediate: true },
)
async function copy(value: string) {
  try {
    await navigator.clipboard.writeText(value)
    message.value = '已复制到剪贴板'
  } catch {
    fallback.value = value
    message.value = '请手动选中并复制地址'
  }
}
async function download() {
  const c = client.value
  try {
    const r = await fetch(c.ext === 'txt' ? props.profile.url + '?format=txt' : link.value, {
      credentials: 'omit',
    })
    if (!r.ok) throw Error()
    const a = document.createElement('a')
    a.href = URL.createObjectURL(await r.blob())
    a.download = 'XVPN.' + c.ext
    a.click()
    setTimeout(() => URL.revokeObjectURL(a.href), 30000)
  } catch {
    message.value = '下载失败，请刷新后重试'
  }
}
</script>
<template>
  <div v-if="profile.active">
    <div class="split">
      <div>
        <label
          >客户端<select v-model="idx">
            <option v-for="(c, i) in clients" :key="i" :value="i">{{ c.name }}</option>
          </select></label
        >
        <fieldset class="routing" :disabled="busy">
          <legend>{{ nodesOnly ? '客户端设置指南' : '代理模式' }}</legend>
          <label :class="{ chosen: smart }">
            <input v-model="mode" type="radio" name="routing-mode" value="smart" />
            智能分流
          </label>
          <label :class="{ chosen: !smart }">
            <input v-model="mode" type="radio" name="routing-mode" value="global" />
            全局代理
          </label>
        </fieldset>
        <p v-if="smart">
          局域网和命中国内规则的流量直连，其他流量走代理。直连网站可看到本地公网 IP。
        </p>
        <p v-else>客户端接管的流量全部通过所选代理节点转发。</p>
        <div v-if="!nodesOnly" class="routing-note">
          <template v-if="changed">
            <small>下方链接和二维码固定使用所选模式，不影响原订阅。</small>
            <button v-if="editable" class="light" :disabled="busy" @click="emit('saveMode', mode)">
              {{ busy ? '保存中…' : '设为所有设备的订阅默认模式' }}
            </button>
            <small v-if="editable">保存后，在使用原地址的设备上刷新订阅即可生效。</small>
          </template>
          <small v-else>当前跟随账号默认模式。已有设备刷新原订阅即可，无需更换地址。</small>
        </div>
        <div v-else class="routing-note">
          <small>节点订阅不含路由规则。请在客户端完成设置。</small>
          <template v-if="client.shadowrocket">
            <template v-if="smart">
              <button class="light" @click="copy(rulesUrl)">复制小火箭分流配置地址</button>
              <small
                >在「配置」中点「＋」添加此地址，选中并使用该配置。将「全局路由」设为「配置」，开启规则自动更新。若下载失败，先连接原节点再更新。</small
              >
            </template>
            <small v-else>将「全局路由」改为「代理」，选择 XVPN 节点。</small>
          </template>
          <small v-else
            >在路由设置中选择「{{
              smart ? '绕过局域网及大陆地址' : '全局代理'
            }}」，并更新路由资源文件。</small
          >
        </div>
        <p>{{ client.help }}</p>
        <div class="row">
          <button @click="copy(link)">{{ nodesOnly ? '复制节点订阅地址' : '复制订阅地址' }}</button>
          <button class="light" @click="download">下载 {{ client.ext.toUpperCase() }}</button>
        </div>
        <p role="status">{{ message }}</p>
        <input
          v-if="fallback"
          :value="fallback"
          readonly
          @focus="($event.target as HTMLInputElement).select()"
        />
      </div>
      <div class="qr"><img v-if="qr" :src="qr" alt="订阅二维码" />扫码订阅</div>
    </div>
    <details>
      <summary>手动填写 · 单节点二维码</summary>
      <div class="split">
        <dl>
          <dt>类型</dt>
          <dd>Shadowsocks</dd>
          <dt>地址</dt>
          <dd>{{ profile.host }}</dd>
          <dt>端口</dt>
          <dd>{{ profile.port }}</dd>
          <dt>加密</dt>
          <dd>{{ profile.method }}</dd>
          <dt>密码</dt>
          <dd>{{ profile.password }}</dd>
        </dl>
        <div class="qr"><img v-if="node" :src="node" alt="单节点二维码" />扫码添加节点</div>
      </div>
    </details>
    <small
      >订阅、文件与二维码包含访问凭据，请勿分享。单节点不含规则，下载的配置文件需手动重新导入。</small
    >
  </div>
  <p v-else>当前无法连接。请检查有效期、剩余流量与节点状态。</p>
</template>
