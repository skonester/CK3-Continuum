'use strict';
const { contextBridge, ipcRenderer } = require('electron');
contextBridge.exposeInMainWorld('continuum', {
  openSave: (slot) => ipcRenderer.invoke('save:open', slot),
  cancelInspection: () => ipcRenderer.invoke('save:cancel'),
  exportReport: () => ipcRenderer.invoke('report:export'),
  checkCompatibility: () => ipcRenderer.invoke('save:lint'),
  gameStatus: () => ipcRenderer.invoke('game:status'),
  chooseGame: () => ipcRenderer.invoke('game:choose'),
  convertSave: (mode) => ipcRenderer.invoke('save:convert', mode)
});
