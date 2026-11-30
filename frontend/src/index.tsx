import { createRoot } from "react-dom/client";
import * as React from "react";
import ReactModal from "react-modal";
import * as Sentry from "@sentry/react";

import "./theme.css";
import "./style.css";

import { I18nProvider, translate } from "./i18n";
import { ThemeProvider } from "./ThemeProvider";
import AppStateProvider from "./AppStateProvider";
import WebsocketProvider from "./WebsocketProvider";
import TimerProvider from "./TimerProvider";
import Root from "./Root";

const WasmProvider = React.lazy(
  async () => await import("./WasmOrRpcProvider"),
);

const bootstrap = (): void => {
  Sentry.init({
    dsn: "https://dfdd871554eb4ab48de73a6575c1117a@o476591.ingest.sentry.io/5516535",
    release: (window as any)._VERSION,
    ignoreErrors: [
      /Promise.*is.*defined/,
      /WebAssembly.*is.*defined/,
      /fetch.*is.*defined/,
      "Can't find variable: fetch",
      "Can't find variable: WebAssembly",
      /Loading chunk.*failed/,
      /ChunkLoadError/,
      /Const declarations are not supported in strict mode/,
    ],
  });

  const root = document.getElementById("root");
  // These render outside (or after the failure of) the I18nProvider, so they
  // read the persisted language directly, at the time they are shown.
  const Fallback = (): React.ReactElement => (
    <>{translate("app.refreshError")}</>
  );
  const Loading = (): React.ReactElement => <>{translate("app.loading")}</>;
  const fallback = <Fallback />;
  ReactModal.setAppElement(root!);
  const root_ = createRoot(root!);

  root_.render(
    <Sentry.ErrorBoundary fallback={fallback}>
      <React.Suspense fallback={<Loading />}>
        <I18nProvider>
          <ThemeProvider>
            <WasmProvider>
              <TimerProvider>
                <AppStateProvider>
                  <WebsocketProvider>
                    <Sentry.ErrorBoundary fallback={fallback}>
                      <Root />
                    </Sentry.ErrorBoundary>
                  </WebsocketProvider>
                </AppStateProvider>
              </TimerProvider>
            </WasmProvider>
          </ThemeProvider>
        </I18nProvider>
      </React.Suspense>
    </Sentry.ErrorBoundary>,
  );
};

bootstrap();
