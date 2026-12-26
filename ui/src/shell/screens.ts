// Which screen each area shows. Start is part of the first load: it is where the app opens.
import StartScreen from '../screens/start/StartScreen.svelte'
import { ScreenStore } from './screen-store.svelte'

const practice = () => import('../screens/practice/PracticeScreen.svelte')
const place = () => import('../screens/places/PlaceScreen.svelte')

export const screens = new ScreenStore(
  {
    lesson: () => import('../screens/lesson/LessonScreen.svelte'),
    course: () => import('../screens/course/CourseScreen.svelte'),
    subject: place,
    folder: place,
    review: practice,
    plan: () => import('../screens/plan/PlanScreen.svelte'),
    practice,
    lab: () => import('../screens/lab/LabScreen.svelte'),
    library: () => import('../screens/library/LibraryScreen.svelte'),
    skills: () => import('../screens/skills/SkillsScreen.svelte'),
    settings: () => import('../screens/settings/SettingsScreen.svelte'),
    kit: () => import('../screens/kit/KitScreen.svelte'),
  },
  { start: StartScreen },
)
