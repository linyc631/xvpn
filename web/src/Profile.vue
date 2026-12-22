<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import QRCode from 'qrcode'
import type { Profile } from './types'
const props = defineProps<{ profile: Profile }>()
const clients = [
  {
    name: 'Clash Verge Rev / FlClash',
    fmt: 'mihomo',
    ext: 'yaml',
    help: '打开「配置」，从 URL 新增订阅，或直接导入 YAML 文件。',
  },
  {
    name: 'Shadowrocket · 小火箭',
    fmt: 'base64',
    ext: 'txt',
    help: '点「＋」，类型选择 Subscribe，粘贴地址。单节点可使用下方二维码或从 TXT 复制链接。',
  },
  {
    name: 'v2rayN / v2rayNG',
    fmt: 'base64',
    ext: 'txt',
    help: '在订阅分组中添加地址并更新，也可从 TXT 复制节点链接。',
  },
  { name: 'Stash', fmt: 'stash', ext: 'yaml', help: '在配置页添加远程订阅，或导入 YAML 文件。' },
  {
    name: 'sing-box',
    fmt: 'singbox',
    ext: 'json',
    help: '导入 JSON，或添加远程配置。此配置提供本地 7890 混合代理端口。',
  },
]
const idx = ref(/iPhone|iPad/.test(navigator.userAgent) ? 1 : 0)
const client = computed(() => clients[idx.value])
const link = computed(() => props.profile.url + '?format=' + client.value.fmt)
const qr = ref(''),
  node = ref(''),
  message = ref(''),
  fallback = ref('')
watch(
  [link, () => props.profile.uri],
  async () => {
    message.value = ''
    fallback.value = ''
    qr.value = ''
    node.value = ''
    if (props.profile.active) {
      qr.value = await QRCode.toDataURL(link.value, { width: 320, margin: 4 })
      node.value = await QRCode.toDataURL(props.profile.uri, { width: 320, margin: 4 })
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
        <p>{{ client.help }}</p>
        <div class="row">
          <button @click="copy(link)">复制订阅地址</button>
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
    <small>订阅、文件与二维码包含访问凭据，请勿分享。单节点和文件需手动更新。</small>
  </div>
  <p v-else>当前无法连接。请检查有效期、剩余流量与节点状态。</p>
</template>
