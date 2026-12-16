<script lang="ts" module>
  // CK3's named heraldic colours.
  const colors: Record<string, string> = {
    red: '#8f2a22', red_dark: '#5f1a17', blue: '#2a5484', blue_light: '#4d86b0', blue_dark: '#1d3557',
    green: '#2f6138', green_light: '#5f8f4e', green_dark: '#1f4227', yellow: '#cf9a32', yellow_light: '#e6c36c', yellow_dark: '#a37322',
    orange: '#b9602a', purple: '#5b2c55', black: '#24211f', white: '#dfd9cc', bone_white: '#e2dcc6',
    grey: '#8a8780', gray: '#8a8780', brown: '#6a4a31'
  };
  const fallback = '#7d8189';
  const tint = (name: string) => colors[name] || fallback;
  const outline = 'M2 2h36v21c0 11-9 17-18 21C11 40 2 34 2 23z';
</script>

<script lang="ts">
  import type { Arms } from '../types';
  let { arms, size = 36 }: { arms: Arms | null; size?: number } = $props();
  const id = $props.id();
  // Simplified: the save's own field, division and charge colours, with a plain cross for the charge.
  const division = $derived.by(() => {
    const pattern = arms?.pattern || '';
    if (/vertical_split/.test(pattern)) return 'M20 0h20v46H20z';
    if (/horizontal_split/.test(pattern)) return 'M0 21h40v25H0z';
    if (/diagonal_split/.test(pattern)) return 'M40 0v46H0z';
    if (/checker|quarter/.test(pattern)) return 'M20 0h20v21H20zM0 21h20v25H0z';
    return '';
  });
</script>

<svg width={size} height={size * 1.15} viewBox="0 0 40 46" aria-hidden="true">
  <clipPath {id}><path d={outline} /></clipPath>
  <g clip-path="url(#{id})">
    <path d="M0 0h40v46H0z" fill={arms ? tint(arms.color1) : fallback} />
    {#if arms && division}<path d={division} fill={tint(arms.color2)} />{/if}
    {#if arms?.emblem}<path d="M17 9h6v9h8v6h-8v12h-6V24H9v-6h8z" fill={tint(arms.emblem)} />{/if}
  </g>
  <path class="edge" d={outline} />
</svg>

<style>
  svg { flex: none; }
  .edge { fill: none; stroke: light-dark(#0005, #fff5); stroke-width: 1.5; }
</style>
