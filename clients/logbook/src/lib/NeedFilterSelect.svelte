<!-- The "Show" choice shared by the DX Cluster and WSJT-X lists, in rows and cards alike. -->
<script lang="ts">
  import type { NeedFilter } from "@shacksuite/ui";

  let { value = $bindable("all") }: { value: NeedFilter } = $props();
</script>

<label class="inline">
  Show
  <select bind:value>
    <option value="all">Everything</option>
    <option value="needed">Needed (new for any award)</option>
    <option value="country">Country needs (new, unconfirmed, new band or mode)</option>
    <option value="atno">New countries only</option>
    <option value="unconfirmed">Not yet confirmed</option>
  </select>
</label>
