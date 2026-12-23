import { useRouter } from "vue-router"

/** Goes to the start instead when the page was opened directly. */
export function useGoBack() {
  const router = useRouter()
  return () => {
    if (router.options.history.state.back) router.back()
    else void router.replace("/")
  }
}
