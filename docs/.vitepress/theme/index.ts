// The documentation site's theme: VitePress's own, in the Bijective documentation style.
import { h } from 'vue'
import DefaultTheme from 'vitepress/theme'
import RepoBadge from './RepoBadge.vue'
import './styles.css'

export default {
  extends: DefaultTheme,
  Layout() {
    return h(DefaultTheme.Layout, null, {
      'nav-bar-content-after': () => h(RepoBadge)
    })
  }
}
