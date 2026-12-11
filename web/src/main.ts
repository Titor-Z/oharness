import { mount } from "svelte";
import App from "./App.svelte";
import { installIconSprite } from "./lib/ui/icons/sprite.ts";
import { applySettings, followSystemTheme } from "./lib/settings/settings.svelte.ts";
import "./app.css";

const target = document.getElementById("app");
if (target === null) throw new Error("缺少 #app 挂载点");
// 主题：默认跟随系统（深色由 body[data-ds-dark-theme] 驱动），
// 设置里的外观选择与 ?theme=dark / ?theme=light 都写进同一个偏好。
applySettings();
followSystemTheme();

installIconSprite();
mount(App, { target });
