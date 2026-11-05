import controlador.Diagrama;
import controlador.Editor;
import principal.FramePrincipal;
import controlador.apoios.GuardaPadraoBrM;
import java.io.*;
import org.w3c.dom.Document;

public class GenFixtures {
    public static void main(String[] args) throws Exception {
        try { run(args); } catch (Throwable t) { t.printStackTrace(); System.exit(1); }
        System.exit(0);
    }

    static void run(String[] args) throws Exception {
        java.awt.EventQueue.invokeAndWait(() -> {
            try {
                FramePrincipal fm = new FramePrincipal();
                Editor ed = fm.getEditor();
                for (int i = 0; i + 1 < args.length; i += 2) {
                    Document doc = util.XMLGenerate.LoadDocument(new File(args[i]));
                    String tp = doc.getDocumentElement().getAttribute("TIPO");
                    Diagrama d = Diagrama.Factory(Diagrama.TipoDeDiagrama.valueOf(tp), ed);
                    if (!d.LoadFromXML(doc, false)) throw new RuntimeException("load failed: " + args[i]);
                    d.setArquivo("");
                    GuardaPadraoBrM seg = new GuardaPadraoBrM(d);
                    seg.versaoDiagrama = "3.3.1";
                    try (ObjectOutputStream out = new ObjectOutputStream(new FileOutputStream(args[i + 1]))) {
                        out.writeObject(seg);
                    }
                    System.out.println("wrote " + args[i + 1] + " (" + d.getListaDeItens().size() + " items)");
                }
            } catch (Exception e) {
                throw new RuntimeException(e);
            }
        });
    }
}
