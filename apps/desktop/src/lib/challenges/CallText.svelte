<script lang="ts">
  // A call of the challenge function. Each argument is isolated, so right-to-left text in one
  // cannot swap places with the next.
  let { fn, args }: { fn: string; args: string[] } = $props();
</script>

{fn}({#each args as arg, i}{i ? ", " : ""}<bdi>{arg}</bdi>{/each})
