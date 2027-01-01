import type {ReactNode} from "react"
import {renderToStaticMarkup} from "react-dom/server"

/** Keep the content and accessibility attributes independent of how Bun loads CSS modules. */
export function renderSemanticMarkup(node: ReactNode): string {
  return renderToStaticMarkup(node).replace(/ class="[^"]*"/g, "")
}
