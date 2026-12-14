// Single SweetAlert2 wrapper for the app (ui.B6, AkiTauri §1.6).
// Theme tokens and titlebar inset live in src/assets/main.css (.swal2-container); call sites never import sweetalert2.

let labels = { ok: 'OK', cancel: 'Cancel' }

export function setPopupLabels(next) {
  labels = next
}

// Modal-only defaults: SweetAlert2 warns when heightAuto or focusCancel are passed to a toast.
const MODAL_DEFAULTS = { heightAuto: false, reverseButtons: true, focusCancel: true }

// SweetAlert2 shows one popup at a time; a toast fired over an open modal replaces it and resolves
// the modal as dismissed (so a confirm reads false). Defer toasts until the active modal closes.
let openModal
let loadedSwal = null

async function loadSwal() {
  if (!loadedSwal) {
    const mod = await import('sweetalert2')
    loadedSwal = mod.default
  }
  return loadedSwal
}

export async function fire(options = {}) {
  const Swal = await loadSwal()
  const settings = { confirmButtonText: labels.ok, cancelButtonText: labels.cancel, ...options }
  if (options.toast) {
    while (openModal) await openModal
    const userDidOpen = settings.didOpen
    settings.didOpen = (el) => {
      el.addEventListener('mouseenter', Swal.stopTimer)
      el.addEventListener('mouseleave', Swal.resumeTimer)
      if (userDidOpen) userDidOpen(el)
    }
    return Swal.fire(settings)
  }
  const result = Swal.mixin(MODAL_DEFAULTS).fire(settings)
  const release = () => {
    if (openModal === closed) openModal = undefined
  }
  const closed = result.then(release, release)
  openModal = closed
  return result
}

export async function confirm(options = {}) {
  const { isConfirmed } = await fire({ icon: 'question', showCancelButton: true, ...options })
  return isConfirmed
}

export const alert = (options = {}) => fire({ icon: 'info', ...options })

export const toast = (options = {}) =>
  fire({
    icon: 'success',
    toast: true,
    position: 'top-end',
    showConfirmButton: false,
    timer: 3000,
    timerProgressBar: true,
    ...options,
  })

// Escape hatches for DialogHost mirrored first-answer-wins close and typed-confirm validation.
export function closeModal() {
  if (openModal && loadedSwal && loadedSwal.isVisible()) loadedSwal.close()
}

export function showValidationMessage(msg) {
  if (loadedSwal) loadedSwal.showValidationMessage(msg)
}
