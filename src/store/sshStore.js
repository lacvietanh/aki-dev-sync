import { ref, computed } from 'vue'

export const sshHosts = ref([])
// Per-user override of the default host, seeded from localStorage at boot. Read-only: nothing writes it; a slot with no explicit host resolves through here, else the first host in ~/.ssh/config.
export const _storedHost = ref(localStorage.getItem('aki-selected-ssh-host') || '')
export const selectedSshHost = computed(() => _storedHost.value || sshHosts.value[0] || '')
// SSH names linked as one computer, loaded on the host; `lastRoutes` is display text only, never a route to use.
export const sshLinks = ref({ status: 'missing', links: [], apart: [] })
export const lastRoutes = ref({})
/** key (project id, or `list`) -> the name being compared right now. */
export const sshChecking = ref({})
export const showSshModal = ref(false)
export const sshConfigText = ref('')
export const hasSshUndo = ref(false)
export const hasSshRedo = ref(false)
