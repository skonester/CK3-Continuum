<script lang="ts" module>
  const paths = {
    back: 'M19 12H5m6-6-6 6 6 6',
    next: 'm9 5 7 7-7 7',
    check: 'm5 12.5 4.5 4.5L19 7.5',
    folder: 'M3 6.5h6l2 2.5h10v10H3z',
    alert: 'M12 9v5m0 3v.01M12 3 2 20.5h20z',
    close: 'm6 6 12 12M6 18 18 6',
    search: 'm20 20-5-5m2-5a7 7 0 1 1-14 0 7 7 0 0 1 14 0Z'
  };
  export type IconName = keyof typeof paths;
</script>

<script lang="ts">
  let { name, size = 18 }: { name: IconName; size?: number } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d={paths[name]} /></svg>

<style>
  svg { flex: none; }
</style>
