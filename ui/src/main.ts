import { mount } from 'svelte'
import './app.css'
import App from './App.svelte'
import { driveFrames } from './lib/ui/frames'

driveFrames()
const target = document.getElementById('app')!

export default mount(App, { target })
