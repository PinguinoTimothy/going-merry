import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { RouterProvider } from "react-router";
import { crearRouter } from "./app/rutas";
import "./styles.css";

const raiz = document.getElementById("root");
if (!raiz) {
  throw new Error("Falta el elemento #root en index.html");
}

createRoot(raiz).render(
  <StrictMode>
    <RouterProvider router={crearRouter()} />
  </StrictMode>,
);
