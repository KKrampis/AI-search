// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 K. Krampis

import { mount } from "svelte";
import "./app.css";
import App from "./App.svelte";

const app = mount(App, { target: document.getElementById("app")! });

export default app;
