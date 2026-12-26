<script lang="ts">
  // One quantity under the drawing: its name in the colour of its meaning, a slider, its value.
  import type { Tone } from './tone'

  interface Props {
    label: string
    text: string
    value: number
    min: number
    max: number
    step: number
    tone?: Tone
    oninput: (value: number) => void
    /** The learner let go of it. */
    onchange?: () => void
  }

  let { label, text, value, min, max, step, tone = 'ink', oninput, onchange }: Props = $props()
  const uid = $props.id()
</script>

<div class="dial tone-{tone}">
  <label for={uid}>{label}</label>
  <output for={uid}>{text}</output>
  <input
    id={uid}
    type="range"
    {min}
    {max}
    {step}
    {value}
    aria-valuetext={text}
    style:--share="{((value - min) / (max - min)) * 100}%"
    oninput={(e) => oninput(Number(e.currentTarget.value))}
    onchange={() => onchange?.()}
  />
</div>

<style>
  .dial {
    display: grid;
    grid-template-columns: 1fr auto;
    flex: 1 1 200px;
    min-width: 0;
    max-width: 340px;
  }

  label {
    color: var(--tone);
    font-size: var(--text-small);
    font-weight: var(--weight-medium);
  }

  output {
    color: var(--text-strong);
    font-size: var(--text-small);
    font-weight: var(--weight-medium);
    font-variant-numeric: tabular-nums;
  }

  input {
    grid-column: 1 / -1;
    width: 100%;
    height: 28px;
    margin: 0;
    background: transparent;
    appearance: none;
    cursor: pointer;
  }

  input::-webkit-slider-runnable-track {
    height: 4px;
    border-radius: var(--radius-pill);
    background: linear-gradient(to right, var(--tone) var(--share), var(--progress-track) var(--share));
  }

  input::-moz-range-track {
    height: 4px;
    border-radius: var(--radius-pill);
    background: var(--progress-track);
  }

  input::-moz-range-progress {
    height: 4px;
    border-radius: var(--radius-pill);
    background: var(--tone);
  }

  input::-webkit-slider-thumb {
    width: 18px;
    height: 18px;
    margin-top: -7px;
    border: 0;
    border-radius: 50%;
    background: var(--tone);
    appearance: none;
  }

  input::-moz-range-thumb {
    width: 18px;
    height: 18px;
    border: 0;
    border-radius: 50%;
    background: var(--tone);
  }

  @media (max-width: 1099px) {
    .dial {
      flex-basis: 150px;
      max-width: 480px;
    }
  }

  @media (pointer: coarse) {
    input {
      height: 36px;
    }
  }
</style>
