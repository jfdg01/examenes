export const cuandoEsElExamen = (faltan: number) =>
  faltan === 0 ? "El examen es hoy" : faltan === 1 ? "Falta 1 día para el examen" : `Faltan ${faltan} días para el examen`;
