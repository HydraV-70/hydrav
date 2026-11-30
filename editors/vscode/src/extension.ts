import * as path from 'path';
import * as fs from 'fs';
import {
    workspace, ExtensionContext, window, debug,
    DebugAdapterDescriptorFactory, DebugAdapterExecutable,
    DebugAdapterDescriptor, DebugSession, ProviderResult
} from 'vscode';
import {
    LanguageClient, LanguageClientOptions, ServerOptions, TransportKind
} from 'vscode-languageclient/node';

let client: LanguageClient;

function findExe(name: string): string | undefined {
    const exe = process.platform === 'win32' ? `${name}.exe` : name;
    for (const folder of workspace.workspaceFolders ?? []) {
        for (const profile of ['release', 'debug']) {
            const p = path.join(folder.uri.fsPath, 'target', profile, exe);
            if (fs.existsSync(p)) { return p; }
        }
    }
    return undefined;
}

// NOTE: return type is `string`, not `string | undefined`
function findServerPath(): string {
    const configured = workspace.getConfiguration('hydrav').get<string>('serverPath');
    if (configured && fs.existsSync(configured)) { return configured; }
    return findExe('hydrav-lsp') ?? 'hydrav-lsp';
}

class HydravAdapterFactory implements DebugAdapterDescriptorFactory {
    createDebugAdapterDescriptor(_session: DebugSession): ProviderResult<DebugAdapterDescriptor> {
        const configured = workspace.getConfiguration('hydrav').get<string>('dapPath');
        if (configured && fs.existsSync(configured)) {
            return new DebugAdapterExecutable(configured, []);
        }
        const found = findExe('hydrav-dap');
        if (found) { return new DebugAdapterExecutable(found, []); }
        window.showErrorMessage(
            'Hydrav: hydrav-dap not found. Build it with `cargo build --release --features full`, ' +
            'or set "hydrav.dapPath" in settings.'
        );
        return undefined;
    }
}

export function activate(context: ExtensionContext) {
    const serverPath: string = findServerPath();
    console.log('Hydrav LSP server:', serverPath);

    const serverOptions: ServerOptions = {
        run: { command: serverPath, transport: TransportKind.stdio },
        debug: { command: serverPath, transport: TransportKind.stdio }
    };

    const clientOptions: LanguageClientOptions = {
        documentSelector: [{ scheme: 'file', language: 'hydrav' }],
        synchronize: { fileEvents: workspace.createFileSystemWatcher('**/*.hv') }
    };

    client = new LanguageClient(
        'hydravLanguageServer',
        'Hydrav Language Server',
        serverOptions,
        clientOptions
    );
    client.start();

    context.subscriptions.push(
        debug.registerDebugAdapterDescriptorFactory('hydrav', new HydravAdapterFactory())
    );
}

export function deactivate(): Thenable<void> | undefined {
    if (!client) { return undefined; }
    return client.stop();
}