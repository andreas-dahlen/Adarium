import {
  LanguageClient,
  Trace,
} from 'vscode-languageclient/node'

export function createLanguageClient(
  serverPath: string,
  projectRoot: string
): LanguageClient {
  const serverOptions = {
    command: serverPath,
    args: ['lsp', '--root', projectRoot, '--verbose'],
  }

  const clientOptions = {
    documentSelector: [
      { scheme: 'file', language: 'javascript' },
      { scheme: 'file', language: 'typescript' },
    ],
    outputChannelName: 'Depend Language Server',
  }

  const client = new LanguageClient(
    'depend',
    'Depend Language Server',
    serverOptions,
    clientOptions,
  )

  client.setTrace(Trace.Verbose)

  return client
}