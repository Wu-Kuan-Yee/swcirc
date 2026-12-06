import { webview } from '@kit.ArkWeb';

/**
 * Main page of the swcirc HarmonyOS NEXT application.
 *
 * The whole user interface is the static web application built by
 * scripts/build-web.sh and copied into entry/src/main/resources/rawfile/web/
 * by scripts/build-harmony.sh. That copy uses the standalone (inline engine)
 * build, because an ArkWeb page opened from a rawfile cannot fetch a separate
 * WebAssembly module from the application bundle. Everything runs locally:
 * no network permission and no remote content are involved.
 */
@Entry
@Component
struct Index {
  private controller: webview.WebviewController = new webview.WebviewController();

  build() {
    Column() {
      Web({ src: $rawfile('web/index.html'), controller: this.controller })
        .javaScriptAccess(true)
        .fileAccess(true)
        .domStorageAccess(true)
        .imageAccess(true)
        .onlineImageAccess(false)
        .zoomAccess(false)
        .width('100%')
        .height('100%')
    }
    .width('100%')
    .height('100%')
  }
}
