<script lang="ts">
  import { render } from "./markdown";
  let { source }: { source: string } = $props();
</script>

<div class="md">{@html render(source)}</div>
