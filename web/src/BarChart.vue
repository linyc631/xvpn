<script setup lang="ts">
import { computed } from 'vue'
const props = defineProps<{
  items: { key: string; label: string; value: number | null; hint?: string; partial?: boolean }[]
  format: (n: number) => string
  dense?: boolean
}>()
const peak = computed(() => Math.max(1, ...props.items.map((x) => x.value || 0)))
function height(v: number | null) {
  if (v == null) return 8
  if (v <= 0) return 4
  return Math.max(8, Math.round((v / peak.value) * 100))
}
function tick(label: string, i: number) {
  if (!props.dense) return label
  const n = Number(label)
  return n % 3 === 0 || i === props.items.length - 1 ? label : ''
}
</script>
<template>
  <div>
    <p class="chart-peak">峰值 {{ format(peak === 1 && items.every((x) => !x.value) ? 0 : peak) }}</p>
    <div class="chart" :class="{ dense }" role="img">
      <div v-for="(item, i) in items" :key="item.key" class="chart-col" :title="item.hint || item.label">
        <span class="chart-val" :class="{ dash: item.value == null }">{{
          item.value == null ? '—' : format(item.value)
        }}</span>
        <div class="chart-track">
          <i
            :class="{ empty: item.value == null, partial: item.partial, zero: item.value === 0 }"
            :style="{ height: height(item.value) + '%' }"
          ></i>
        </div>
        <span class="chart-lab">{{ tick(item.label, i) }}</span>
      </div>
    </div>
  </div>
</template>
