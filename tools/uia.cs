// Cliente mínimo do UI Automation nativo (o que o Narrador usa), para o smoke
// test. Os métodos `_` só ocupam a posição na vtable.
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;

[ComImport, Guid("30cbe57d-d9d0-452a-ab13-7ac5ac4825ee"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IUia {
    void _1(); void _2(); void _3();
    IUiaElement ElementFromHandle(IntPtr hwnd);
    void _5();
    IUiaElement GetFocusedElement();
    void _7(); void _8(); void _9(); void _10(); void _11(); void _12(); void _13(); void _14(); void _15(); void _16(); void _17(); void _18();
    [return: MarshalAs(UnmanagedType.IUnknown)] object CreateTrueCondition();
}
[ComImport, Guid("d22108aa-8ac5-49a5-837b-37bbb3d7591e"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IUiaElement {
    void _1(); void _2(); void _3();
    IUiaArray FindAll(int scope, [MarshalAs(UnmanagedType.IUnknown)] object condition);
    void _5(); void _6(); void _7();
    [return: MarshalAs(UnmanagedType.Struct)] object GetCurrentPropertyValue(int property);
    void _9(); void _10(); void _11(); void _12(); void _13();
    [return: MarshalAs(UnmanagedType.IUnknown)] object GetCurrentPattern(int pattern);
}
[ComImport, Guid("14314595-b4bc-4055-95f2-58f2e42c9855"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IUiaArray {
    int Length { get; }
    IUiaElement GetElement(int index);
}
[ComImport, Guid("fb377fbe-8ea6-46d5-9c73-6499642d3059"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IUiaInvoke { void Invoke(); }
[ComImport, Guid("94cf8058-9b8d-4ab9-8bfd-4cd0a33c8c70"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IUiaToggle { void Toggle(); }
[ComImport, Guid("a8efa66a-0fda-421a-9194-38021f3578ea"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IUiaSelectionItem { void Select(); }

public class Node {
    readonly IUiaElement el;
    public Node(IUiaElement element) { el = element; }
    object Value(int id) { return el.GetCurrentPropertyValue(id); }
    public string Name { get { return Value(30005) as string; } }
    public string Type {
        get {
            int t = (int)Value(30003);
            return t == 50000 ? "Button" : t == 50002 ? "CheckBox" : t == 50013 ? "RadioButton"
                : t == 50011 ? "MenuItem" : t.ToString();
        }
    }
    public bool Checked { get { return Value(30086) is int && (int)Value(30086) == 1; } }
    public bool Selected { get { return Value(30079) is bool && (bool)Value(30079); } }
    public void Invoke() { ((IUiaInvoke)el.GetCurrentPattern(10000)).Invoke(); }
    public void Select() { ((IUiaSelectionItem)el.GetCurrentPattern(10010)).Select(); }
}

public static class Uia {
    static readonly IUia client = (IUia)Activator.CreateInstance(
        Type.GetTypeFromCLSID(new Guid("e22ad333-b25f-460c-83d0-0581107395c9")));
    public static Node From(IntPtr hwnd) { return new Node(client.ElementFromHandle(hwnd)); }
    public static string FocusedName() { return new Node(client.GetFocusedElement()).Name; }
    /// scope: 2 = filhos, 4 = descendentes.
    public static Node[] Find(IntPtr hwnd, int scope) {
        var found = client.ElementFromHandle(hwnd).FindAll(scope, client.CreateTrueCondition());
        var list = new List<Node>();
        for (int i = 0; i < found.Length; i++) list.Add(new Node(found.GetElement(i)));
        return list.ToArray();
    }
}
