"use strict";
var __createBinding = (this && this.__createBinding) || (Object.create ? (function(o, m, k, k2) {
    if (k2 === undefined) k2 = k;
    var desc = Object.getOwnPropertyDescriptor(m, k);
    if (!desc || ("get" in desc ? !m.__esModule : desc.writable || desc.configurable)) {
      desc = { enumerable: true, get: function() { return m[k]; } };
    }
    Object.defineProperty(o, k2, desc);
}) : (function(o, m, k, k2) {
    if (k2 === undefined) k2 = k;
    o[k2] = m[k];
}));
var __setModuleDefault = (this && this.__setModuleDefault) || (Object.create ? (function(o, v) {
    Object.defineProperty(o, "default", { enumerable: true, value: v });
}) : function(o, v) {
    o["default"] = v;
});
var __importStar = (this && this.__importStar) || function (mod) {
    if (mod && mod.__esModule) return mod;
    var result = {};
    if (mod != null) for (var k in mod) if (k !== "default" && Object.prototype.hasOwnProperty.call(mod, k)) __createBinding(result, mod, k);
    __setModuleDefault(result, mod);
    return result;
};
Object.defineProperty(exports, "__esModule", { value: true });
exports.deactivate = exports.activate = void 0;
const path = __importStar(require("path"));
const fs = __importStar(require("fs"));
const vscode_1 = require("vscode");
const node_1 = require("vscode-languageclient/node");
let client;
function findExe(name) {
    const exe = process.platform === 'win32' ? `${name}.exe` : name;
    for (const folder of vscode_1.workspace.workspaceFolders ?? []) {
        for (const profile of ['release', 'debug']) {
            const p = path.join(folder.uri.fsPath, 'target', profile, exe);
            if (fs.existsSync(p)) {
                return p;
            }
        }
    }
    return undefined;
}
// NOTE: return type is `string`, not `string | undefined`
function findServerPath() {
    const configured = vscode_1.workspace.getConfiguration('hydrav').get('serverPath');
    if (configured && fs.existsSync(configured)) {
        return configured;
    }
    return findExe('hydrav-lsp') ?? 'hydrav-lsp';
}
class HydravAdapterFactory {
    createDebugAdapterDescriptor(_session) {
        const configured = vscode_1.workspace.getConfiguration('hydrav').get('dapPath');
        if (configured && fs.existsSync(configured)) {
            return new vscode_1.DebugAdapterExecutable(configured, []);
        }
        const found = findExe('hydrav-dap');
        if (found) {
            return new vscode_1.DebugAdapterExecutable(found, []);
        }
        vscode_1.window.showErrorMessage('Hydrav: hydrav-dap not found. Build it with `cargo build --release --features full`, ' +
            'or set "hydrav.dapPath" in settings.');
        return undefined;
    }
}
function activate(context) {
    const serverPath = findServerPath();
    console.log('Hydrav LSP server:', serverPath);
    const serverOptions = {
        run: { command: serverPath, transport: node_1.TransportKind.stdio },
        debug: { command: serverPath, transport: node_1.TransportKind.stdio }
    };
    const clientOptions = {
        documentSelector: [{ scheme: 'file', language: 'hydrav' }],
        synchronize: { fileEvents: vscode_1.workspace.createFileSystemWatcher('**/*.hv') }
    };
    client = new node_1.LanguageClient('hydravLanguageServer', 'Hydrav Language Server', serverOptions, clientOptions);
    client.start();
    context.subscriptions.push(vscode_1.debug.registerDebugAdapterDescriptorFactory('hydrav', new HydravAdapterFactory()));
}
exports.activate = activate;
function deactivate() {
    if (!client) {
        return undefined;
    }
    return client.stop();
}
exports.deactivate = deactivate;
//# sourceMappingURL=extension.js.map