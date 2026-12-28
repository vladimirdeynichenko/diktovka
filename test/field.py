"""Окно с полем ввода для проверки вставки в Linux: содержимое поля пишет в файл."""
import sys, tkinter
root = tkinter.Tk()
var = tkinter.StringVar()
var.trace_add("write", lambda *_: open(sys.argv[1], "w", encoding="utf-8").write(var.get()))
e = tkinter.Entry(root, textvariable=var, width=80)
e.pack()
root.after(300, e.focus_force)
root.mainloop()
