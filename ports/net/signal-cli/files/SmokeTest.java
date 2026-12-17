import java.sql.DriverManager;
import org.signal.libsignal.protocol.ecc.ECPrivateKey;

class SmokeTest {
    public static void main(String[] args) throws Exception {
        if (ECPrivateKey.generate().serialize().length != 32) {
            throw new AssertionError("libsignal JNI key generation failed");
        }
        try (var connection = DriverManager.getConnection("jdbc:sqlite::memory:");
             var statement = connection.createStatement();
             var result = statement.executeQuery("SELECT 1")) {
            if (!result.next() || result.getInt(1) != 1) {
                throw new AssertionError("SQLite JDBC query failed");
            }
        }
    }
}
