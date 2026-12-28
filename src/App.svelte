<script lang="ts">
  import icon from "../icon.svg";
  import { get_platform } from "./lib/platform";
  import Desktop from "./widgets/Desktop.svelte";
  import Mobile from "./widgets/Mobile.svelte";
  import Shell from "./widgets/Shell.svelte";

  const platform = get_platform();
</script>

<svelte:head>
  <link rel="icon" href={icon} />
  <title>Pupu</title>
</svelte:head>

{#if platform === "desktop"}
  <Shell>
    <Desktop />
  </Shell>
{:else if platform === "web"}
  <div class="w-dvw h-dvh">
    <Desktop />
  </div>
{:else}
  <div class="w-dvw h-dvh">
    <Mobile />
  </div>
{/if}
