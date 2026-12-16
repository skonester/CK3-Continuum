'use strict';
const { contextBridge, ipcRenderer, webUtils } = require('electron');
contextBridge.exposeInMainWorld('continuum', {
  listSaves: () => ipcRenderer.invoke('saves:list'),
  browse: (title) => ipcRenderer.invoke('saves:browse', title),
  addDropped: (file) => ipcRenderer.invoke('saves:drop', webUtils.getPathForFile(file)),
  reveal: (path) => ipcRenderer.invoke('saves:reveal', path),
  inspect: (path) => ipcRenderer.invoke('saves:inspect', path),
  lint: (path) => ipcRenderer.invoke('saves:lint', path),
  convert: (request) => ipcRenderer.invoke('saves:convert', request),
  exportReport: (path) => ipcRenderer.invoke('report:export', path),
  cancel: () => ipcRenderer.invoke('job:cancel'),
  bundledReferences: () => ipcRenderer.invoke('references:bundled'),
  gameStatus: () => ipcRenderer.invoke('game:status'),
  chooseGame: () => ipcRenderer.invoke('game:choose'),
  launchGame: () => ipcRenderer.invoke('game:launch'),
  onProgress: (listener) => { ipcRenderer.on('progress', (_event, phase) => listener(phase)); }
});
