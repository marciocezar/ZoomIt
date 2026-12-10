// Resumo estatístico para estudo: contagens e nomes de APIs importadas.
// Não exporta código descompilado nem desassemblado.
import ghidra.app.script.GhidraScript;
import ghidra.program.model.listing.*;
import ghidra.program.model.symbol.*;
import ghidra.program.model.mem.*;
import ghidra.program.model.address.*;
import java.util.*;

public class RzSummary extends GhidraScript {
  public void run() throws Exception {
    Program p = currentProgram;
    println("RZ|program|" + p.getName() + "|" + p.getLanguageID() + "|" + p.getCompilerSpec().getCompilerSpecID());
    println("RZ|image_base|" + p.getImageBase());
    for (MemoryBlock b : p.getMemory().getBlocks())
      println("RZ|section|" + b.getName() + "|" + b.getSize() + "|" + (b.isExecute()?"x":"-") + (b.isWrite()?"w":"-"));
    FunctionManager fm = p.getFunctionManager();
    int internal = 0, thunks = 0;
    for (Function f : fm.getFunctions(true)) { if (f.isThunk()) thunks++; else internal++; }
    println("RZ|functions|" + internal + "|thunks|" + thunks + "|external|" + fm.getExternalFunctions().next() );
    // Imports por biblioteca e número de referências a cada API de interesse
    SymbolTable st = p.getSymbolTable();
    ReferenceManager rm = p.getReferenceManager();
    TreeMap<String,Integer> perLib = new TreeMap<>();
    String[] watch = {"MagInitialize","MagSetFullscreenTransform","MagSetWindowSource","MagSetWindowTransform","MagSetFullscreenColorEffect",
      "RegisterHotKey","UnregisterHotKey","SetWindowsHookExW","Shell_NotifyIconW","SetWindowDisplayAffinity","BitBlt","StretchBlt",
      "D3D11CreateDevice","CreateDirect3D11DeviceFromDXGIDevice","RoGetActivationFactory","MFCreateSinkWriterFromURL","MFStartup",
      "SetClipboardData","OpenClipboard","GdipSaveImageToFile","CreateWindowExW","UpdateLayeredWindow","SetLayeredWindowAttributes",
      "SetTimer","GetCursorInfo","DrawIconEx","MonitorFromPoint","GetDpiForWindow","SetThreadDpiAwarenessContext","RegCreateKeyExW",
      "PlaySoundW","CreateFontIndirectW","WinHttpOpen","InternetOpenW"};
    Set<String> w = new HashSet<>(Arrays.asList(watch));
    TreeMap<String,Integer> refs = new TreeMap<>();
    SymbolIterator it = st.getExternalSymbols();
    while (it.hasNext()) {
      Symbol s = it.next();
      String lib = s.getParentNamespace().getName();
      perLib.merge(lib, 1, Integer::sum);
      String n = s.getName();
      if (w.contains(n)) {
        int c = 0;
        // referências ao thunk/ponteiro IAT
        for (Reference r : s.getReferences()) {
          Address from = r.getFromAddress();
          ReferenceIterator ri = rm.getReferencesTo(from);
          int sub = 0; while (ri.hasNext()) { ri.next(); sub++; }
          c += Math.max(sub, 1);
        }
        refs.put(lib + "!" + n, c);
      }
    }
    for (Map.Entry<String,Integer> e : perLib.entrySet()) println("RZ|lib|" + e.getKey() + "|" + e.getValue());
    for (Map.Entry<String,Integer> e : refs.entrySet()) println("RZ|api_refs|" + e.getKey() + "|" + e.getValue());
    for (String n : watch) if (!refs.keySet().stream().anyMatch(k -> k.endsWith("!" + n))) println("RZ|api_absent|" + n);
    int strings = 0;
    for (Data d : p.getListing().getDefinedData(true)) if (d.hasStringValue()) strings++;
    println("RZ|defined_strings|" + strings);
  }
}
