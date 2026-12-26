<script lang="ts">
  // The speed of the walk and the area up to a moment: solid above the axis, striped below it.
  import { region } from './area'
  import Hatch from './Hatch.svelte'
  import Line from '../kit/Line.svelte'
  import type { View } from '../kit/view'
  import { SPAN, TURN, walk } from './math'

  let { view, to }: { view: View; to: number } = $props()
  const uid = $props.id()
</script>

<Hatch id="{uid}-hatch" />
<path class="plus" d={region(view, walk, 0, Math.min(to, TURN))} />
<path class="minus" fill="url(#{uid}-hatch)" d={region(view, walk, TURN, to)} />
<Line d={view.path(walk, [0, SPAN])} tone={2} width={3.5} />
<Line d="M{view.sx(to)} {view.sy(0)}V{view.sy(walk(to))}" tone={1} width={2.5} />

<style>
  .plus {
    fill: var(--link-3);
    fill-opacity: 0.45;
  }

  .minus {
    stroke: var(--link-3);
    stroke-width: 1.5;
  }
</style>
